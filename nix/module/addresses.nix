lib:
let
  bracketed =
    address: if lib.hasInfix ":" address && !lib.hasPrefix "[" address then "[${address}]" else address;
  loopbackOfWildcard = {
    "0.0.0.0" = "127.0.0.1";
    "[::]" = "[::1]";
  };
in
{
  socketAddress = address: port: "${bracketed address}:${toString port}";
  localUrl =
    address: port:
    let
      host = bracketed address;
    in
    "http://${loopbackOfWildcard.${host} or host}:${toString port}";
}
