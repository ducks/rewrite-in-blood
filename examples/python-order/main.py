import sys


def order(data):
    if len(data) > 4096:
        raise ValueError()
    counts = {}
    for line in data.decode("utf8").split("\n"):
        name = line.strip(" \t\r")
        if name:
            counts[name] = counts.get(name, 0) + 1
    return "".join(f"{name_count}\t{name}\n" for name, name_count in
                   sorted(counts.items(), key=lambda pair: -pair[1])).encode()


if __name__ == "__main__":
    try:
        sys.stdout.buffer.write(order(sys.stdin.buffer.read(4097)))
    except ValueError:
        sys.stderr.buffer.write(b"invalid\n")
        sys.exit(2)
