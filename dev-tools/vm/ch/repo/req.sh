#!/bin/bash
# req.sh 'JSON' : one backend request, print the events briefly
echo "$1" | /usr/libexec/man-installer/man-installer-backend request > /root/req.out 2>&1; c=$?
python3 - <<'P'
import json
for l in open('/root/req.out'):
    try: e=json.loads(l)
    except Exception: print('RAW', l.strip()); continue
    t=e.get('type')
    if t=='log': continue
    if t=='progress': print('  progress %.2f %s'%(e['fraction'],e['detail'])); continue
    print(json.dumps(e)[:1500])
P
echo "EXIT=$c"
