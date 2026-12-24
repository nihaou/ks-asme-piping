# SolidCraft KS·ASME 배관 라우팅·피팅·밸브·형강

SolidWorks Routing 스타일의 **SolidCraft용 KS·ASME 표준 배관 라우팅·피팅·밸브·구조용 형강 플러그인**입니다.

- **최신 버전:** `v0.9.0`
- **지원 호스트:** SolidCraft `0.61.0` 이상 (`0.71.0` SI 물리 카드 `physical_card`, 도면 저장소 `storage@0.1`, 네이티브 간섭/클리어런스 `inspect.interference`/`inspect.clearance`, 중공 편심 로프트 `solid.loft` 및 `design.links_changed` 완전 지원, `craft:plugin@0.2.0`)
- **자동 업데이트:** SolidCraft `Preferences > Plugins`에서 새 릴리스 자동 감지 지원 (`updates.github: nihaou/ks-asme-piping`)

---

## 주요 기능

- **8분할 상용 플랜트·SolidWorks Routing 스타일 리본 메뉴 구성**
  1. **배관 라우팅 (`route-pipe`)**: 스케치 선분 및 **3축 연동(Associative) 3D 바디 모서리 체인**을 따라 KS(SPP/SPPS) · ASME(B36.10) 배관, 자동 1.5D LR / 1.0D SR / **사용자 지정 반경 R(mm)** 엘보우, **반투명 보온재 피복(`insulation_thickness`, 간섭 오탐 방지 0.2mm 간극)**, **라인 번호(`line_number`) 및 KS A 0503 / ASME A13.1 유체 서비스 식별 색상(`fluid_service`)**, **단조 티(T) 보강 칼라 포함 T 분기**, 리듀서, **끝단면 강체 조인트 연동 플랜지**를 생성합니다.
  2. **배관 경로 수정 (`edit-pipe`)**: 이미 만든 배관을 삭제하지 않고 뷰포트에서 선택해 **인플레이스(In-Place)**로 수정합니다. 직각(마이터) 코너에 엘보우 사후 추가, 1.5D LR ↔ 1D SR ↔ 사용자 R 반경 변경, 직각 복원(전체 일괄 · **클릭 지점 최근접 코너 1개** · 코너 1~6번 개별 지정), **비평면 3D 전환 코너 포함 전 구간 3D 원호 엘보우 변환(`sketch.create3d` + `arc3d`)**, 관경(DN)·스케줄·재질 변경, 스케치 연장 선분 자동 합류·경로 교체 및 **끝단 강체 연동 플랜지 사후 추가**를 지원합니다.
  3. **파이프·경로 플랜지 부착 (`attach-flange`)**: **기존 파이프 끝단 면(`face`)·원형 모서리(`edge`) 다중 선택(강체 조인트 연동)**, **파이프 원통 외벽(`face`) 중간 클릭 삽입 + 뷰포트 드래그·360° 회전 원통 조인트(`joint_mode`) + 안전 절단(맞댐 쌍 플랜지·가스켓 `rigid_group` 일체 이동)**, 1/4(25%)·정중앙(50%)·3/4(75%) 원클릭 스냅 프리셋 및 외경 기반 **DN 자동 감지**를 지원합니다.
  4. **밸브 삽입 (`insert-valve`)**: **다중 파이프 원통 외벽(`face`) 일괄 선택**, 끝단 면/모서리, 3D 모서리, 스케치 선분에 게이트·글로브(보닛+핸드휠), 볼·버터플라이(스템+레버), 체크(점검 커버) 밸브를 삽입합니다. **`joint_mode` 원통 조인트 + `joint.rigid_group`**으로 실행 직후 3D 뷰포트에서 밸브와 양쪽 상대 플랜지·가스켓을 한 덩어리로 직접 드래그 이동 및 핸드휠 360° 회전할 수 있습니다.
  5. **파이프 연장·분기 피팅 (`extend-pipe`)**: 기존 파이프 원통 외벽 또는 끝단에서 **직관 연장 · 90°/45° 엘보(LR/SR/지정 R) · 규격 티(T) · 45° Y형 라테럴 티(`wye45`) · 4방 크로스(`cross`) · 동심/편심 레듀서(BOP 바닥평탄 / TOP 상단평탄, `solid.loft`) · 엔드 캡 · 외벽 분기 지관(`branch_tap`)**을 연속 조립하며, 편심 출구 축에 끝단 플랜지를 자동 정렬합니다.
  6. **배관 서포트·행거 배치 (`place-support`, NEW in v0.9.0)**: 다중 파이프 원통 외벽에 **U-볼트(베이스+육각너트), 파이프 슈(보온 배관용), 클램프 행거(행거 로드), 트러니언 스탠드** 4종을 배치합니다. **보온 두께 여유, 자동 등간격 배열(`repeat_spacing_mm`), ASME B31.1 권장 최대 지지간격 실시간 안내, 뷰포트 드래그·회전 원통 조인트**를 지원하며 파이프와 0간섭(0.2mm 간극)으로 설계됩니다.
  7. **배관 간섭·유량 검증 (`check-piping`, NEW in v0.9.0)**: SolidCraft `v0.71.0` 네이티브 **`inspect.interference`(3D 간섭)** 및 **`inspect.clearance`(최소 이격거리)** 검사, **충돌 바디 뷰포트 즉시 강조 선택**, **공관 vs 만수(운전) 중량(kg)**, **Darcy-Weisbach 유속(m/s)·압력손실(kPa/100m)·과유속 경고**, **플랜지 볼트·가스켓 소요량 총계**를 산출하고 **`storage@0.1`**을 통해 `piping-bom` 패널에 영구 기록합니다.
  8. **원점 단품 & 경로 형강 생성 (`make`)**: 배관 피팅(동심/편심 BOP·TOP 레듀서 포함)·플랜지·밸브 단품 및 KS 구조용 형강(H형강, ㄷ형강, ㄱ형강, IPE, 정사각관)을 원점 또는 **선택한 스케치 직선·3D 모서리 경로를 따라 일괄 생성**합니다.
- **물리 재질(PBR) · 도면 BOM(`assembly.bom`) 자동 합산 · 인터랙티브 BOM 패널 (`v0.5.0`)**
  - **`.sc` 라이브러리 절대 행렬 배치(`occurrence.move`) & 조작부 포함 밸브 `.sc`**: 미리보기와 실제 적용이 0.00 mm 오차로 100% 일치하며 뷰포트에 불필요한 주황색 기준 평면을 남기지 않습니다. 지정 재질(`SUS304`, `Copper`, `PVC` 등) 선택 시 PBR 외관과 BOM 물리 밀도가 일관되게 반영됩니다.
  - **SI 공학 물성 카드(`physical_card`) & PBR 외관 프리셋 10종**: 탄소강(SPP/A106), SUS304, SUS316, 아연도금강관(SPP-G), 동관(Copper), PVC/UPVC, 덕타일 주철, 구조용 강재(SS275/SS400), 가스켓(PTFE/EPDM), **반투명 보온재(Glass Wool / Mineral Wool, 불투명도 0.42)** — SolidCraft `v0.70+` SI 밀도·탄성계수·포아송비 카드를 자동 등록합니다.
  - **실시간 BOM & 도면 Parts List 동일 규격 자동 수량 합산**: 위치 태그(`[End]`, `[MidPipe] A/B`, `MatingFlangeIn/Out`)와 X/Y/Z 축 방향에 관계없이 동일 규격 플랜지(`FLG-...`), 밸브(`VLV-...`), 가스켓(`GSK-...`), 서포트(`SUP-...`), 보온재(`INS-...`)를 1줄로 자동 합산하고 볼트 사양(`bolt_spec`)·라인번호·유체 사양을 기록합니다.
  - **실시간 BOM 도킹 패널 (`piping-bom`)**: 구분(배관·피팅·플랜지·가스켓·밸브·서포트·보온재·형강), 재질, 외형 치수, 중량 및 **최근 간섭·유량 검증 결과**를 실시간 표시하며(`design.changed` + `design.links_changed` 자동 갱신), 상단 **[간섭·유량 검증]** 버튼과 행 클릭 `select.set` 3D 뷰포트 강조 선택을 지원합니다.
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
1. [Releases](https://github.com/nihaou/ks-asme-piping/releases/latest)에서 `ks-asme-piping-0.9.0.zip`을 다운로드합니다.
2. SolidCraft에서 **Preferences > Plugins > Install plugin…** 으로 ZIP 파일을 선택해 설치합니다.

---

## 선택 사항: `.sc` 패밀리 라이브러리 설치 (`piping-lib`)

### 방법 A: 미리 빌드된 라이브러리 ZIP 바로 다운로드 (권장 · Python 불필요)
1. [ks-asme-piping-lib Releases](https://github.com/nihaou/ks-asme-piping-lib/releases/latest)에서 최신 `piping-lib-v0.5.2.zip`을 내려받아 압축을 풉니다.
2. SolidCraft **Preferences > Plugins**에서 `piping-lib` 읽기 전용 폴더를 압축 해제한 `piping-lib` 폴더로 지정합니다.
3. 구버전 `piping-lib`이 연결되어 있으면 플러그인이 `library_index.json` 버전을 자동 감지해 BOM 패널과 로그에 업데이트 경고와 다운로드 링크를 표시하고, 안전하게 파라메트릭 모드로 자동 폴백합니다.

### 방법 B: 로컬에서 직접 생성
1. 이 저장소를 클론하거나 소스 ZIP을 내려받습니다.
2. `generate_library.bat`을 실행해 `piping-lib/` 폴더를 생성합니다(불필요한 `.bak` 파일은 자동 정리됩니다).
3. SolidCraft **Preferences > Plugins** 설치/갱신 시 `piping-lib` 읽기 전용 폴더로 생성된 경로를 지정합니다.

---

## 소스에서 빌드 및 테스트

- **요구 도구:** Rust (`wasm32-unknown-unknown` 타깃), `wasm-tools`, Python 3, `solidcraft-cli`
- **빌드:** `build.bat` 실행 (한글/영문 WASM 컴포넌트 및 설치 ZIP 빌드)
- **검증:**
  ```powershell
  cargo test --lib
  cargo clippy --target wasm32-unknown-unknown -- -D warnings
  solidcraft-cli plugin check ks-asme-piping-0.9.0.zip --json
  solidcraft-cli plugin test . --json --require-cases
  ```

---

## 라이선스

[MIT License](LICENSE)
