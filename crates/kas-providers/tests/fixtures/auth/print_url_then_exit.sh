#!/bin/sh
echo "Open https://cursor.com/loginDeepControl?challenge=PLACEHOLDER in your browser"
i=0
while [ "$i" -lt 10 ]; do
  echo "Waiting for browser… ($i)"
  sleep 0.1
  i=$((i + 1))
done
exit 0
