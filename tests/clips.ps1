$ErrorActionPreference='Stop'
New-Item -ItemType Directory -Force vendor/videos | Out-Null
ffmpeg -n -f lavfi -i 'testsrc2=size=1920x1080:rate=30' -f lavfi -i 'sine=frequency=400:duration=8' -filter:a volume=0.03 -vf 'drawbox=x=0:y=0:w=iw:h=ih:color=0x12dfaf:t=50,drawbox=x=350:y=300:w=300:h=480:color=0x12dfaf:t=fill' -t 8 -preset ultrafast -c:v libx264 -pix_fmt yuv420p -c:a aac vendor/videos/test.mp4
foreach($ext in 'mov','mkv','avi'){ffmpeg -n -i vendor/videos/test.mp4 -c copy "vendor/videos/test.$ext"}
ffmpeg -n -i vendor/videos/test.mp4 -t 3 -c:v libvpx-vp9 -deadline realtime -cpu-used 8 -c:a libopus vendor/videos/test.webm
