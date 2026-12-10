#!/usr/bin/env bash
set -e
mkdir -p assets
ffmpeg -v error -i videos/blooming_whiterose_flower_720.mp4 -ss 1 -t 47 \
  -vf "crop=900:540:190:180,fps=24,scale=200:120:force_original_aspect_ratio=increase,crop=200:120,format=gray" \
  -f rawvideo pipe:1 > /tmp/bloom.raw
python3 - <<'EOF'
import zlib
data = open('/tmp/bloom.raw','rb').read()
open('assets/bloom.bin','wb').write(zlib.compress(data, 9))
print('assets/bloom.bin', len(data), '->', __import__('os').path.getsize('assets/bloom.bin'))
EOF
