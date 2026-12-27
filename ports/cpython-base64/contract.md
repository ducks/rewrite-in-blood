# CPython base64 filter

Port the default piped stdin encoding mode of CPython Lib/base64.py for callers transferring small binary attachments. Accept 0–4096 arbitrary bytes, standard padded alphabet, 57 input bytes per line and LF after every nonempty encoded line. Empty input produces no bytes. Status 0 and empty stderr on working pipes. No files or side effects. Preserve byte order. Cross the 57-byte boundary with non-UTF-8 data.

Properties EMPTY, PADDING, ALPHABET and WRAP cover this boundary. Outside scope are interactive stdin, option parsing, decoding, larger files, filenames and I/O failures. Reject oversize input in the bounded adapter with status 2. Keep python3 -m base64 for all other modes and rollback. No changes to CPython.
