@echo off
chcp 65001 > nul
echo ============================================================
echo  SolidCraft KS/ASME 배관 플러그인 한·영 동시 빌드 (v0.5.2)
echo ============================================================
echo.

echo [1/5] 한글판 WebAssembly 빌드 중 (default)...
cargo build --release --target wasm32-unknown-unknown
if errorlevel 1 (
    echo [오류] 한글판 cargo build 실패. rustup target add wasm32-unknown-unknown 실행 여부를 확인하세요.
    pause
    exit /b 1
)
wasm-tools component new target\wasm32-unknown-unknown\release\ks_asme_piping.wasm -o piping-ko.wasm
if errorlevel 1 (
    echo [오류] 한글판 wasm-tools 변환 실패.
    pause
    exit /b 1
)

echo.
echo [2/5] 영문판 WebAssembly 빌드 중 (--features en)...
cargo build --release --target wasm32-unknown-unknown --features en
if errorlevel 1 (
    echo [오류] 영문판 cargo build 실패.
    pause
    exit /b 1
)
wasm-tools component new target\wasm32-unknown-unknown\release\ks_asme_piping.wasm -o piping-en.wasm
if errorlevel 1 (
    echo [오류] 영문판 wasm-tools 변환 실패.
    pause
    exit /b 1
)

echo.
echo [3/5] WASI 미포함 인터페이스 검증 중...
wasm-tools component wit piping-ko.wasm | findstr /i "wasi:" > nul
if not errorlevel 1 (
    echo [경고] piping-ko.wasm에서 WASI 임포트가 감지되었습니다.
) else (
    echo [확인] piping-ko.wasm 정상 (craft:plugin@0.2.0)
)
wasm-tools component wit piping-en.wasm | findstr /i "wasi:" > nul
if not errorlevel 1 (
    echo [경고] piping-en.wasm에서 WASI 임포트가 감지되었습니다.
) else (
    echo [확인] piping-en.wasm 정상 (craft:plugin@0.2.0)
)

echo.
echo [4/5] 한글판 설치 ZIP 패키징 중...
python -c "import json, zipfile, os; pj=json.load(open('plugin.json',encoding='utf-8')); ver=pj['version']; raw=json.dumps(pj,ensure_ascii=False,separators=(',',':')).encode('utf-8'); assert len(raw)<65536, f'KO plugin.json too large: {len(raw)}'; out=f'ks-asme-piping-v{ver}-ko-install.zip'; z=zipfile.ZipFile(out,'w',zipfile.ZIP_DEFLATED); z.writestr('plugin.json',raw); z.write('piping-ko.wasm','piping.wasm'); [z.write(os.path.join('icons',n),'icons/'+n) for n in sorted(os.listdir('icons'))]; z.close(); print(f'생성 완료(한글판): {out} (plugin.json {len(raw)} bytes)')"
if errorlevel 1 (
    echo [오류] 한글판 ZIP 패키징 실패.
    pause
    exit /b 1
)

echo.
echo [5/5] 영문판 설치 ZIP 패키징 중...
python -c "import json, zipfile, os; pj=json.load(open('plugin.en.json',encoding='utf-8')); ver=pj['version']; raw=json.dumps(pj,ensure_ascii=False,separators=(',',':')).encode('utf-8'); assert len(raw)<65536, f'EN plugin.json too large: {len(raw)}'; out=f'ks-asme-piping-v{ver}-en-install.zip'; z=zipfile.ZipFile(out,'w',zipfile.ZIP_DEFLATED); z.writestr('plugin.json',raw); z.write('piping-en.wasm','piping.wasm'); [z.write(os.path.join('icons',n),'icons/'+n) for n in sorted(os.listdir('icons'))]; z.close(); print(f'생성 완료(영문판): {out} (plugin.json {len(raw)} bytes)')"
if errorlevel 1 (
    echo [오류] 영문판 ZIP 패키징 실패.
    pause
    exit /b 1
)

echo.
echo ============================================================
echo  완료! 원하는 언어의 설치 파일을 SolidCraft에 설치하세요:
echo   - 한글판: ks-asme-piping-v0.5.2-ko-install.zip
echo   - 영문판: ks-asme-piping-v0.5.2-en-install.zip
echo  (SolidCraft: Preferences ^> Plugins ^> Install plugin...)
echo ============================================================
pause
