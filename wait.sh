#!/usr/bin/env bash
# wait.sh: wait (up to ~170 s) for the newest run and print job states
r=dvjn-agent/ears; id=$(gh run list -R $r -b linux-checks -L 1 --json databaseId -q '.[0].databaseId'); echo $id
for _ in $(seq 8); do [ "$(gh run view $id -R $r --json status -q .status)" = completed ] && break; sleep 20; done
gh run view $id -R $r --json jobs -q '.jobs[]|"\(.name) \(.status) \(.conclusion)"'
