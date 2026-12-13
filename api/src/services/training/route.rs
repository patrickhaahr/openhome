pub const MAX_ROUTE_POINTS: usize = 300;

pub type Fix = [f64; 2];

pub fn decode(encoded: &str) -> impl Iterator<Item = Fix> {
    let bytes = encoded.as_bytes();
    let mut at = 0;
    let (mut lat, mut lon) = (0_i64, 0_i64);
    std::iter::from_fn(move || {
        lat += signed(bytes, &mut at)?;
        lon += signed(bytes, &mut at)?;
        Some([lat as f64 / 1e5, lon as f64 / 1e5])
    })
    .fuse()
    .filter(|[lat, lon]| (-90.0..=90.0).contains(lat) && (-180.0..=180.0).contains(lon))
}

fn signed(bytes: &[u8], at: &mut usize) -> Option<i64> {
    let (mut result, mut shift) = (0_i64, 0_u32);
    loop {
        let byte = i64::from(*bytes.get(*at)?) - 63;
        if byte < 0 || shift > 30 {
            return None;
        }
        *at += 1;
        result |= (byte & 0x1f) << shift;
        shift += 5;
        if byte < 0x20 {
            break;
        }
    }
    Some(if result & 1 == 1 {
        !(result >> 1)
    } else {
        result >> 1
    })
}

#[must_use]
pub fn downsample(fixes: Vec<Fix>, limit: usize) -> Vec<Fix> {
    if fixes.len() <= limit || limit < 2 {
        return fixes;
    }
    let last = fixes.len() - 1;
    (0..limit)
        .map(|index| fixes[index * last / (limit - 1)])
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const GOOGLE_EXAMPLE: &str = "_p~iF~ps|U_ulLnnqC_mqNvxq`@";

    fn same(actual: impl Iterator<Item = Fix>, expected: &[Fix]) {
        let actual: Vec<_> = actual.collect();
        assert_eq!(actual.len(), expected.len());
        for (fix, want) in actual.iter().zip(expected) {
            assert!((fix[0] - want[0]).abs() < 1e-6 && (fix[1] - want[1]).abs() < 1e-6);
        }
    }

    #[test]
    fn decodes_the_documented_google_example() {
        same(
            decode(GOOGLE_EXAMPLE),
            &[[38.5, -120.2], [40.7, -120.95], [43.252, -126.453]],
        );
    }

    #[test]
    fn keeps_what_it_can_parse_of_a_truncated_string() {
        same(
            decode("_p~iF~ps|U_ulLnnqC_mqN"),
            &[[38.5, -120.2], [40.7, -120.95]],
        );
    }

    #[test]
    fn rejects_text_that_is_not_a_polyline() {
        assert_eq!(decode("").next(), None);
        assert_eq!(decode("route-stand-in").next(), None);
        assert_eq!(decode("\u{7f}\u{1}").next(), None);
    }

    #[test]
    fn downsampling_keeps_both_ends_and_the_order() {
        let fixes: Vec<Fix> = (0..1000).map(|i| [f64::from(i), 0.0]).collect();
        let kept = downsample(fixes, 300);
        assert_eq!(kept.len(), 300);
        assert_eq!(kept[0][0].to_bits(), 0.0_f64.to_bits());
        assert_eq!(kept[299][0].to_bits(), 999.0_f64.to_bits());
        assert!(kept.windows(2).all(|pair| pair[0][0] < pair[1][0]));
    }

    #[test]
    fn a_short_route_is_left_alone() {
        let fixes = vec![[1.0, 2.0], [3.0, 4.0]];
        assert_eq!(downsample(fixes.clone(), 300).len(), fixes.len());
    }
}
