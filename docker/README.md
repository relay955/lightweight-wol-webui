# Docker 배포

Windows의 Docker Desktop에서 프로젝트 루트를 빌드 컨텍스트로 사용합니다. Node.js 24와 npm으로 WebUI를 빌드하고 Rust 서버와 함께 `lightweight-wol-webui:local` 이미지에 넣습니다. Linux 서버의 Compose는 전송받은 이미지 tar를 사용합니다.

## 서버 준비 및 배포

Windows PowerShell에서 프로젝트 루트를 열고 실행합니다.

```powershell
.\docker\setup.ps1
.\docker\dist.ps1
```

- `setup.ps1`은 서버 주소, SSH 포트(기본 22), 계정(기본 `root`), 배포 폴더(기본 `~/lightweight-wol-webui`)를 확인해 `docker/dist.config.json`에 저장합니다. 서버의 Docker와 Compose를 확인하고 SQLite용 `./data` 권한을 `10001:10001`로 설정한 뒤 `.env`, Compose 파일과 서버 스크립트를 준비합니다. 비루트 SSH 계정은 폴더 권한 설정에 `sudo`가 필요합니다.
- `dist.ps1`은 서버의 CPU 아키텍처와 Compose 이미지 태그를 확인합니다. 이미지를 빌드하고 tar와 Compose 파일을 SCP로 전송한 뒤, 서버에서 `load.sh`, `stop.sh`, `start.sh`를 순서대로 실행합니다. 이후 배포는 `dist.ps1`만 실행하면 됩니다.
- 접속 정보를 바꾸려면 `.\docker\setup.ps1 -Reconfigure`를 실행합니다. `.env`나 서버 스크립트를 갱신하려면 `.\docker\setup.ps1`을 다시 실행합니다. 바뀐 설정은 다음 배포나 컨테이너 재시작 때 적용됩니다. 두 스크립트는 종료 전에 4초 대기합니다.
- PowerShell 실행 정책에 막히면 `powershell -ExecutionPolicy Bypass -File .\docker\dist.ps1`처럼 실행할 수 있습니다.

## 서버 설정

`setup.ps1`에서 입력한 값은 Compose 파일 옆 `.env`에 권한 `600`으로 저장됩니다. Enter는 현재 값을 유지하고, `-`는 선택값을 Compose 기본값으로 되돌립니다. JWT 키 입력은 화면에 표시되지 않으며 첫 설정에서 Enter를 누르면 무작위 키를 생성합니다.

| 키 | 기본값 또는 형식 | 용도 |
|---|---|---|
| `WOL_PORT` | `25533` | Linux 호스트에서 WebUI가 수신할 포트 |
| `WOL_IMAGE` | `lightweight-wol-webui:local` | 서버에 로드할 로컬 이미지 태그 |
| `WOL_JWT_SECRET` | 64자리 16진수 | 로그인 세션 서명 키 |
| `WOL_BROADCAST_IP` | `192.168.0.255` | 대상 LAN의 IPv4 브로드캐스트 주소 |

서버는 LAN에 Wake-on-LAN 패킷을 보내기 위해 Linux 호스트 네트워크를 사용합니다. WebUI와 Windows 에이전트는 호스트의 `WOL_PORT`로 접속합니다. SQLite 파일은 배포 폴더의 `./data/app.db`에 남습니다. [Docker 호스트 네트워크 문서](https://docs.docker.com/engine/network/drivers/host/)

## 이미지 파일만 빌드

```powershell
.\docker\build.ps1
```

기본값은 `linux/amd64`, `lightweight-wol-webui:local`, `docker\lightweight-wol-webui.tar`입니다. `-Platform linux/arm64`로 ARM64 타깃을 선택할 수 있고, `-Image`와 `-OutputPath`로 태그와 tar 경로를 지정할 수 있습니다.

## Linux 서버에서 수동 조작

배포 폴더에서 실행합니다. 각 스크립트는 자신의 위치를 기준으로 Compose와 tar를 찾습니다.

```sh
cd ~/lightweight-wol-webui
./load.sh          # 전송된 lightweight-wol-webui.tar 로드
./start.sh         # 서비스 시작
./stop.sh          # 서비스 중지
./logs.sh          # 마지막 200줄 출력 후 로그 계속 보기
./logs.sh 1000 wol # wol 서비스 로그 마지막 1000줄부터 보기
```
