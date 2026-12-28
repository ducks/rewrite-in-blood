set -eu
find corpus skills skills.json templates guides schemas upstream examples solutions -type f ! -name '*.pyc' | LC_ALL=C sort > assets.txt
