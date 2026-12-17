#!/usr/bin/env bash
# Fails when a tracked or staged file looks like personal data: a real user
# folder, a scan export, a database. Fixtures use the users "Example"/"Ejemplo".
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"

status=0

forbidden_files='\.(csv|db|sqlite3?|swiperules|log|lnk|rpp|rpp-bak)$'
if files=$(git ls-files | grep -iE "$forbidden_files"); then
  echo "Files that must not be committed:"
  echo "$files"
  status=1
fi

user_folder='([A-Za-z]:|/[a-z])[\\/]+Users[\\/]+(?!Example\b|Ejemplo\b|Public\b|<)[^\\/\s"<>|]+'
if matches=$(git grep -nIP "$user_folder" -- ':!scripts/check-privacy.sh'); then
  echo "Paths to a real user folder:"
  echo "$matches"
  status=1
fi

if [ "$status" -eq 0 ]; then
  echo "No personal data found."
fi
exit "$status"
