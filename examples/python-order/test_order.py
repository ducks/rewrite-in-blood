from main import order
assert order(b" z\na\n") == b"1\tz\n1\ta\n"
assert order(b"\t\r\n") == b""
