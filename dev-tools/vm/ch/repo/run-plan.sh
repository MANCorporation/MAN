#!/bin/bash
# run-plan.sh PLAN.json : run the backend, print phase/result lines
/usr/libexec/man-installer/man-installer-backend request < "$1" > /root/$(basename "$1").events 2>&1
code=$?
grep -E '"type":"(step|done|error)"' /root/$(basename "$1").events | sed -E 's/.*"title":"([^"]*)".*/  step: \1/; s/.*"type":"done","message":"([^"]*)".*/  DONE: \1/; s/.*"type":"error","message":"([^"]*)".*/  ERROR: \1/'
echo "  exit=$code"
