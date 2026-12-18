use reqwest::Client;
use serde::Deserialize;
use serde_json::json;

use super::{Failure, Library, Remote, graphql};

#[cfg(test)]
mod tests;

const LIBRARY: &str = "
query HardcoverLibrary($after: Int!, $limit: Int!) {
  me {
    id
    user_books(where: {id: {_gt: $after}, status_id: {_in: [1, 2, 3]}},
               order_by: {id: asc}, limit: $limit) {
      id book_id status_id
      book { title pages }
      edition { id pages isbn_10 isbn_13 }
      user_book_reads(order_by: {id: desc}, limit: 1) {
        id finished_at progress_pages edition { id pages isbn_10 isbn_13 }
      }
    }
  }
}";

const STATUS: &str = "
mutation HardcoverStatus($id: Int!, $status: Int!) {
  update_user_book(id: $id, object: {status_id: $status}) {
    error
    user_book {
      id status_id
      user_book_reads(order_by: {id: desc}, limit: 1) {
        id finished_at progress_pages edition { id pages }
      }
    }
  }
}";

const PROGRESS: &str = "
mutation HardcoverProgress($id: Int!, $pages: Int!) {
  update_user_book_read(id: $id, object: {progress_pages: $pages}) {
    error
    user_book_read { id progress_pages }
  }
}";

#[derive(Deserialize)]
struct Member {
    id: i64,
    user_books: Vec<UserBook>,
}

#[derive(Deserialize)]
struct UserBook {
    id: i64,
    book_id: i64,
    status_id: i64,
    book: Book,
    edition: Option<Edition>,
    user_book_reads: Vec<Read>,
}

#[derive(Deserialize)]
struct Book {
    title: String,
    pages: Option<i64>,
}

#[derive(Deserialize)]
struct Edition {
    isbn_10: Option<String>,
    isbn_13: Option<String>,
    id: Option<i64>,
    pages: Option<i64>,
}

#[derive(Deserialize)]
struct Read {
    id: i64,
    finished_at: Option<String>,
    progress_pages: Option<i64>,
    edition: Option<Edition>,
}

impl UserBook {
    fn into_remote(self) -> Result<Remote, Failure> {
        let read = self.user_book_reads.into_iter().next();
        let active = read.as_ref().filter(|r| r.finished_at.is_none());
        let edition = read
            .as_ref()
            .and_then(|r| r.edition.as_ref())
            .or(self.edition.as_ref());
        let total = read
            .as_ref()
            .and_then(|r| r.edition.as_ref()?.pages)
            .or_else(|| self.edition.as_ref().and_then(|e| e.pages))
            .or(self.book.pages)
            .filter(|&n| n > 0);
        let (status, progress) = match self.status_id {
            1 => ("planning", 0),
            2 => (
                "reading",
                active.and_then(|r| r.progress_pages).unwrap_or(0),
            ),
            3 => (
                "complete",
                total.or_else(|| read.as_ref()?.progress_pages).unwrap_or(0),
            ),
            _ => return Err(Failure::Invalid),
        };
        if self.book_id <= 0 || self.book.title.trim().is_empty() || progress < 0 {
            return Err(Failure::Invalid);
        }
        Ok(Remote {
            media_id: self.book_id.to_string(),
            title: self.book.title,
            format: "book".into(),
            unit: "page".into(),
            total: total.filter(|&n| n >= progress),
            status: status.into(),
            progress,
            context: json!({"id": self.id, "read_id": active.map(|r| r.id), "edition_id":edition.and_then(|e|e.id),
                "isbn_10":edition.and_then(|e|e.isbn_10.as_ref()),
                "isbn_13":edition.and_then(|e|e.isbn_13.as_ref())}),
        })
    }
}

pub async fn pull(client: &Client, url: &str, token: &str) -> Result<Library, Failure> {
    const LIMIT: usize = 100;
    let mut entries = Vec::new();
    let mut account = None;
    let mut after = 0;
    loop {
        let data = graphql(
            client,
            url,
            token,
            LIBRARY,
            json!({"after": after, "limit": LIMIT}),
        )
        .await?;
        let [member]: [Member; 1] =
            serde_json::from_value(data["me"].clone()).map_err(|_| Failure::Invalid)?;
        if member.id <= 0 || account.is_some_and(|id| id != member.id) {
            return Err(Failure::Invalid);
        }
        account = Some(member.id);
        let last = member.user_books.len() < LIMIT;
        for book in member.user_books {
            if book.id <= after {
                return Err(Failure::Invalid);
            }
            after = book.id;
            if let Ok(remote) = book.into_remote() {
                entries.push(remote);
            }
        }
        if last {
            return Ok(Library {
                account: member.id.to_string(),
                entries,
            });
        }
    }
}

pub async fn push(
    client: &Client,
    url: &str,
    token: &str,
    remote: &Remote,
    status: &str,
    progress: i64,
) -> Result<(), Failure> {
    let desired = status_id(status)?;
    if desired == 2 && (progress < 0 || remote.total.is_some_and(|n| progress >= n)) {
        return Err(Failure::Invalid);
    }
    let mut read_id = remote.context["read_id"].as_i64();
    if status != remote.status {
        let id = remote.context["id"].as_i64().ok_or(Failure::Invalid)?;
        let data = graphql(
            client,
            url,
            token,
            STATUS,
            json!({"id": id, "status": desired}),
        )
        .await?;
        let result = &data["update_user_book"];
        let book = &result["user_book"];
        if !result["error"].is_null() || book["id"] != id || book["status_id"] != desired {
            return Err(Failure::Invalid);
        }
        if desired != 2 || progress == 0 {
            return Ok(());
        }
        let read = &book["user_book_reads"][0];
        if !read["finished_at"].is_null()
            || (remote.context["edition_id"].is_number()
                && read["edition"]["id"] != remote.context["edition_id"])
            || read["edition"]["pages"]
                .as_i64()
                .is_some_and(|n| n > 0 && progress >= n)
        {
            return Err(Failure::Invalid);
        }
        read_id = read["id"].as_i64();
    } else if desired != 2 || progress == remote.progress {
        return Ok(());
    }

    let id = read_id.ok_or(Failure::Invalid)?;
    let data = graphql(
        client,
        url,
        token,
        PROGRESS,
        json!({"id": id, "pages": progress}),
    )
    .await?;
    let result = &data["update_user_book_read"];
    let read = &result["user_book_read"];
    if !result["error"].is_null() || read["id"] != id || read["progress_pages"] != progress {
        return Err(Failure::Invalid);
    }
    Ok(())
}

pub(super) async fn current(
    client: &Client,
    url: &str,
    token: &str,
    account: i64,
    remote: &Remote,
) -> Result<Option<Remote>, Failure> {
    let id = remote.context["id"].as_i64().ok_or(Failure::Invalid)?;
    let data = graphql(client, url, token, LIBRARY, json!({"after":id-1,"limit":1})).await?;
    let [member]: [Member; 1] =
        serde_json::from_value(data["me"].clone()).map_err(|_| Failure::Invalid)?;
    if member.id != account {
        return Err(Failure::Auth);
    }
    member
        .user_books
        .into_iter()
        .find(|row| row.id == id)
        .map(UserBook::into_remote)
        .transpose()
}

fn status_id(status: &str) -> Result<i64, Failure> {
    match status {
        "planning" => Ok(1),
        "reading" => Ok(2),
        "complete" => Ok(3),
        _ => Err(Failure::Invalid),
    }
}

pub(super) async fn absent(
    client: &Client,
    url: &str,
    token: &str,
    account: i64,
    book: i64,
) -> Result<bool, Failure> {
    let query = "query Membership($book: Int!) {
        me { id user_books(where: {book_id: {_eq: $book}}, limit:1) { id } }
    }";
    let data = graphql(client, url, token, query, json!({"book":book})).await?;
    let member = &data["me"][0];
    if member["id"] != account {
        return Err(Failure::Auth);
    }
    member["user_books"]
        .as_array()
        .map(Vec::is_empty)
        .ok_or(Failure::Invalid)
}

pub(super) async fn create(
    client: &Client,
    url: &str,
    token: &str,
    book: i64,
    edition: Option<i64>,
    status: &str,
) -> Result<(), Failure> {
    let status = status_id(status)?;
    let mutation = "mutation AddReading($book:Int!, $status:Int!, $edition:Int) {
        insert_user_book(object:{book_id:$book, status_id:$status, edition_id:$edition}) {
          error user_book {book_id status_id edition_id}
        }
    }";
    let data = graphql(
        client,
        url,
        token,
        mutation,
        json!({"book":book,"status":status,"edition":edition}),
    )
    .await?;
    let result = &data["insert_user_book"];
    let saved = &result["user_book"];
    if !result["error"].is_null()
        || saved["book_id"] != book
        || saved["status_id"] != status
        || edition.is_some_and(|id| saved["edition_id"] != id)
    {
        return Err(Failure::Invalid);
    }
    Ok(())
}
