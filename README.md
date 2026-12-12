# SolidCraft KS·ASME 배관 라우팅·피팅·밸브·형강

SolidWorks Routing 스타일의 **SolidCraft용 KS·ASME 표준 배관 라우팅·피팅·밸브·구조용 형강 플러그인**입니다.

- **최신 버전:** `v0.3.0`
- **지원 호스트:** SolidCraft `0.61.0` 이상 (`craft:plugin@0.2.0`)
- **자동 업데이트:** SolidCraft `Preferences > Plugins`에서 새 릴리스 자동 감지 지원 (`updates.github: nihaou/ks-asme-piping`)

---

## 주요 기능

- **4분할 리본 메뉴 구성**
  1. **배관 라우팅 (`route-pipe`)**: 스케치 선분 및 **3D 바디 모서리(비평면 3D 모서리 체인 포함)**를 따라 KS(SPP/SPPS) · ASME(B36.10) 배관, 분기(T), 리듀서, 끝단 플랜지를 자동 라우팅 및 `Piping_Library` 컴포넌트로 분리 생성합니다.
  2. **경로 플랜지 부착 (`attach-flange`)**: 스케치 선분, 3D 바디 모서리, **기존 배관 끝단의 원형 모서리(Circular Rim)**에 KS B 1503 (5K/10K/16K/20K) · ASME B16.5 (150#/300#) 슬립온·웰드넥·블라인드 플랜지를 자동 동축 정렬 부착합니다.
  3. **밸브 삽입 (`insert-valve`)**: 게이트·글로브·볼·체크·버터플라이 밸브를 면간거리(Face-to-Face) 규격에 맞춰 스케치 선분·3D 모서리·배관 끝단 원형 모서리에 삽입합니다.
  4. **원점 단품 생성 (`make`)**: 배관 피팅, 플랜지, 밸브 및 KS 구조용 형강(H형강, ㄷ형강, ㄱ형강, IPE, 정사각관) 단품을 생성합니다.
- **3D 모서리 경로 & 물리 재질(PBR) · BOM 연동 (`v0.3.0`)**
  - **3D 바디 모서리 라우팅 & 자동 체인 정렬**: 다중 모서리를 임의 순서로 클릭해도 `model.edges`로 연결 순서와 진행 방향을 자동 복원해 양 끝단 플랜지가 항상 실제 자유단에 정확히 안착합니다.
  - **배관 끝단 원형 모서리 직접 플랜지/밸브 부착**: 기존 파이프의 끝단 원형 모서리만 클릭해도 `model.faces`와 교차 검증해 중심점·외향 법선으로 플랜지·밸브를 자동 배치합니다.
  - **물리 재질 & PBR 외관 프리셋 8종**: 탄소강(SPP/A106), SUS304, SUS316, 아연도금강관(SPP-G), 동관(Copper), PVC/UPVC, 덕타일 주철, 구조용 강재(SS275/SS400)의 실제 밀도와 PBR 외관을 적용해 BOM 중량을 정확히 산출합니다.
  - **배관 라우팅 컴포넌트화 & 도면 Parts List 완전 집계**: `route-pipe`로 생성된 배관도 `Piping_Library` 하위 컴포넌트로 자동 구성되어 `assembly.bom` 도면 부품표에 품번·규격·재질·중량이 빠짐없이 기록됩니다.
  - **실시간 BOM 도킹 패널 (`piping-bom`) 강화**: 재질(`Material`) 열을 추가하고, BOM 행 클릭 시 `select.set`으로 3D 뷰포트에서 해당 부재를 즉시 강조 선택합니다.
- **패밀리 테이블 `.sc` 라이브러리 지원 (`tools/generate_piping_library.py`)**
  - `piping-lib/`에 KS/ASME 규격별 `.sc` 패밀리 테이블을 미리 생성해 `component.insert_design`(`reuse: true`)으로 타임라인과 트리를 깔끔하게 유지할 수 있습니다.
- **SolidCraft v0.61.0 네이티브 연동 (`v0.2.0`)**
  - **도면 Parts List(부품표) & 표제란 자동 연동**: 생성되는 모든 배관·피팅·플랜지·밸브·형강 컴포넌트에 KS/ASME 표준 `part_number`, `description`, `properties`(`standard`, `category`)를 자동 기록합니다.
  - **네이티브 길이 수식 입력 (`unit: "mm"`)**: 배관·형강 길이, 플랜지/밸브 오프셋, 가스켓 간격 입력란에서 설계 단위 변환과 수식 입력(`500+250`, `2 in`)을 지원합니다.
  - **비오염 패밀리 인덱스 사전 검증**: `piping-lib/library_index.json`을 사전 확인해 빈 `piping-lib` 폴더나 미생성 항목에서도 트랜잭션 오류 없이 파라메트릭으로 안전하게 폴백합니다.
  - **공식 리본/메뉴 `label` & `model_group: false`**: `배관·형강` 통합 드롭다운으로 Model 리본 중복 버튼을 정리했습니다.
- **실시간 배관·형강 BOM 도킹 패널 (`piping-bom`)**
  - 활성 도면의 B-rep 치수와 중량을 자동 집계해 규격별 수량·길이·중량을 도킹 패널(`ui@0.1` + `design@0.1`)에 실시간 표시합니다.

---

## SolidCraft 설치 방법

### 방법 1: URL로 바로 설치 (권장 · 자동 업데이트 연동)
1. SolidCraft에서 **Preferences > Plugins > Install from URL…** 을 클릭합니다.
2. 아래 저장소 주소를 입력하고 **Review package**를 누릅니다:
   ```text
   nihaou/ks-asme-piping
   ```
3. 권한 확인 창에서 **`file` 명령 그룹**을 승인하고(외부 `.sc` 패밀리 라이브러리를 사용할 경우 `piping-lib` 폴더 경로 선택), **Install**을 클릭합니다.

### 방법 2: Releases에서 ZIP 다운로드 후 설치
1. [Releases](https://github.com/nihaou/ks-asme-piping/releases/latest)에서 `ks-asme-piping-0.3.0.zip`을 다운로드합니다.
2. SolidCraft에서 **Preferences > Plugins > Install plugin…** 으로 ZIP 파일을 선택해 설치합니다.

---

## 선택 사항: `.sc` 패밀리 라이브러리 생성 (`piping-lib`)

1. 이 저장소를 클론하거나 소스 ZIP을 내려받습니다.
2. `generate_library.bat`을 실행해 `piping-lib/` 폴더를 생성합니다.
3. SolidCraft **Preferences > Plugins** 설치/갱신 시 `piping-lib` 읽기 전용 폴더로 생성된 경로를 지정합니다.

---

## 소스에서 빌드 및 테스트

- **요구 도구:** Rust (`wasm32-unknown-unknown` 타깃), `wasm-tools`, Python 3, `solidcraft-cli`
- **빌드:** `build.bat` 실행 (한글/영문 WASM 컴포넌트 및 설치 ZIP 빌드)
- **검증:**
  ```powershell
  cargo test --lib
  cargo clippy --target wasm32-unknown-unknown -- -D warnings
  solidcraft-cli plugin check ks-asme-piping-0.3.0.zip --json
  solidcraft-cli plugin test . --json --require-cases
  ```

---

## 라이선스

[MIT License](LICENSE)
