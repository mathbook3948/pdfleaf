# pdfleaf

[![CI](https://github.com/mathbook3948/pdfleaf/actions/workflows/check.yml/badge.svg)](https://github.com/mathbook3948/pdfleaf/actions/workflows/check.yml)
[![Crates.io](https://img.shields.io/crates/v/pdfleaf.svg)](https://crates.io/crates/pdfleaf)
[![Documentation](https://docs.rs/pdfleaf/badge.svg)](https://docs.rs/pdfleaf)
[![License](https://img.shields.io/crates/l/pdfleaf)](#라이선스)

[English](README.md) | 한국어

PDF를 사람이 읽는 순서대로 Markdown으로 바꿉니다. 순수 Rust로 만들었고, API가 작으며, 긴 파일은 필요한 쪽만 골라 읽을 수 있습니다.

검색 색인이나 언어 모델에 PDF를 넣는 프로그램을 위한 라이브러리입니다. 파일이 글자를 그리는 순서가 아니라 사람이 읽는 순서로, 쪽마다 구조가 살아 있는 글을 돌려줍니다. 다른 PDF 라이브러리 없이 PDF 명세를 보고 직접 만들었습니다.

## 설치

```bash
cargo add pdfleaf
```

Rust 1.100 이상이 필요합니다. 클론한 저장소에서 명령줄 예제로 바로 써 볼 수도 있습니다.

```bash
git clone https://github.com/mathbook3948/pdfleaf
cd pdfleaf
cargo run --release --example to_markdown -- file.pdf
```

## 사용법

```rust
fn main() -> pdfleaf::Result<()> {
    let document = pdfleaf::Document::open("report.pdf")?;
    println!("{} pages", document.page_count());
    println!("{}", document.markdown(..)?);
    Ok(())
}
```

`Document::markdown`은 0부터 세는 쪽 번호 범위를 받습니다. 제목 단계는 문서 전체를 보고 정하므로, 어떤 범위로 읽어도 같은 쪽은 같은 단계가 나옵니다. 그래서 처음 일부만 읽을 때 모든 쪽을 한 번 훑고, 그다음부터는 읽는 범위만큼만 비용이 듭니다.

```rust
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let bytes = std::fs::read("report.pdf")?;
    let document = pdfleaf::Document::from_bytes(bytes)?;
    let first_three = document.markdown(0..3)?;
    let from_the_fifth = document.markdown(4..)?;
    Ok(())
}
```

결과는 문자열 하나이고, 쪽마다 1부터 세는 `<!-- page N -->` 표시 뒤에 이어집니다. 아래는 선으로 그린 표가 있는 테스트 파일(`crates/pdfleaf/tests/fixtures/bordered-table-with-colspan-header.pdf`)의 실제 결과입니다.

```markdown
<!-- page 1 -->

Before the table.

| Fruit prices | | Unit |
| --- | --- | --- |
| Apple | 1.20 | kg |
| Pear | 2.50 | kg |

After the table.
```

공개 API는 `Document`의 `open`, `from_bytes`, `page_count`, `markdown`과 `Error`, `ErrorKind`, `Result`가 전부입니다.

## 읽는 것

- 단순 글꼴, Type 3 글꼴, 복합 글꼴의 글자. 유니코드 대응표가 없는 글꼴은 내장된 글꼴 파일로 읽고, 내장되지 않은 한중일 글꼴은 중국어, 일본어, 한국어 문자 모음과 기존 CMap으로 읽습니다.
- 여러 단, 사이드바, 캡션을 넘나드는 읽기 순서. 세로쓰기는 오른쪽 열부터 한 열을 한 줄로 읽습니다.
- GitHub 표로 옮기는 표. 선으로 그린 표는 병합된 칸까지 읽고, 선이 없는 표는 열을 맞춘 글자에서 찾습니다.
- 문서 전체를 보고 정한 제목 단계, 중첩된 글머리표와 번호 목록(라틴, 전각, 원문자, 한자 숫자), 굵은 글씨와 기울임, 웹, 메일, FTP 링크, `[^n]` 참조와 정의로 옮긴 각주.
- 위첨자와 아래첨자는 `<sup>`, `<sub>`로 옮깁니다.
- 쪽 번호와 반복되는 머리글, 바닥글. 여러 쪽을 함께 읽을 때는 걸러 냅니다(쪽 하나만으로는 무엇이 반복되는지 알 수 없습니다).
- 선택 콘텐츠. 기본으로 숨겨 둔 레이어의 글자와 선은 뺍니다.
- 빈 사용자 암호로 열리는 암호화 파일. 40~128비트 RC4, AES-128, AES-256을 지원합니다.

## 읽지 않는 것

- 스캔한 쪽. OCR이 없어서 글자를 찍은 그림에서는 글을 얻지 못합니다.
- 이미지. 꺼내지도, 설명하지도 않습니다.
- 주석과 양식 필드 안의 글. 링크 주석은 주소만 읽습니다.
- 직각이 아닌 각도로 쓴 글, 곡선을 따라 한 글자씩 놓은 글.
- 암호가 필요한 파일. 사용자 암호가 걸려 있으면 `ErrorKind::Encrypted`로 거절합니다. 소유자 암호만 걸린 파일은 그대로 읽습니다.

PDF에서 글을 뽑으면 어느 정도 손실은 피할 수 없습니다. 제목, 표, 목록은 글자가 쪽에 놓인 모양으로 찾기 때문에, 흔치 않은 배치는 평범한 문단으로 나올 수 있습니다. 결과가 이상하면 파일과 함께 알려 주세요.

## 오류와 한도

모든 호출은 `pdfleaf::Result`를 돌려줍니다. `Error::kind`로 `ErrorKind`를 얻습니다.

| 종류 | 뜻 |
| --- | --- |
| `Io` | 디스크에서 파일을 읽지 못했습니다. |
| `NotPdf` | PDF처럼 시작하지 않고 PDF 객체도 없습니다. |
| `Damaged` | pdfleaf에 필요한 부분이 손상됐고, 대신 쓸 만한 것도 없습니다. |
| `Encrypted` | pdfleaf가 열 수 없는 방식으로 암호화됐거나 암호가 필요합니다. |
| `Unsupported` | 꼭 필요한 곳에 pdfleaf가 읽지 못하는 기능을 씁니다. |
| `PageOutOfRange` | 쪽 번호가 마지막 쪽을 넘었습니다. |
| `LimitExceeded` | 메모리, 쪽 내용, 중첩 깊이가 pdfleaf의 한도를 넘습니다. |

`ErrorKind`는 `#[non_exhaustive]`이므로 `match`할 때 와일드카드 갈래를 남겨 두세요.

손상된 파일은 읽을 수 있는 만큼 읽습니다. 읽지 못한 쪽은 한도를 넘은 쪽을 포함해 표시만 남고, `markdown`은 범위 안의 어느 쪽도 읽지 못했을 때만 첫 쪽의 오류를 돌려줍니다. 한도 때문이었다면 `ErrorKind::LimitExceeded`입니다.

pdfleaf는 모르는 사람이 보낸 파일을 읽는 데 쓰라고 만들었습니다. 패닉하지 않도록 만들었고 악의적이거나 손상된 파일로 테스트하지만, 퍼저는 아직 돌리지 않았습니다. 파일에 적힌 숫자로 크기가 정해지는 할당은 모두 한도가 있습니다. 예를 들어 스트림 하나는 128 MiB, 한 쪽의 스트림은 합쳐서 512 MiB를 넘지 않고, 객체는 64단계까지만 중첩되며, 상호 참조 색인은 객체 800만 개까지만 받습니다. 한도를 넘은 파일은 메모리가 바닥나는 대신 실패하거나 그 쪽을 잃습니다.

## 기여와 보안

기여를 환영합니다. 개발 환경, 검사, 커밋 방식은 [CONTRIBUTING.md](https://github.com/mathbook3948/pdfleaf/blob/main/.github/CONTRIBUTING.md)에 있습니다. 설계 결정은 [docs](https://github.com/mathbook3948/pdfleaf/blob/main/docs/README.md)에, 변경 내역은 [changelog](https://github.com/mathbook3948/pdfleaf/blob/main/CHANGELOG.md)에 있습니다.

pdfleaf를 패닉시키거나, 멈추게 하거나, 메모리를 다 쓰게 만드는 파일은 공개 이슈 대신 [SECURITY.md](https://github.com/mathbook3948/pdfleaf/blob/main/.github/SECURITY.md)에 적힌 대로 [비공개 취약점 제보](https://github.com/mathbook3948/pdfleaf/security/advisories/new)로 알려 주세요.

## 성능

한 컴퓨터(2.3 GHz Xeon 4코어, 15.7 GiB)에서 잰 결과입니다. 시간은 한 프로세스에서 미리 한 번 돌린 뒤 파일 하나를 바꾸는 데 걸린 시간이고, 메모리는 파일을 한 번만 바꾸는 별도 프로세스의 최대 사용량입니다.

| 입력 | pdfleaf | pdf.js | pdfminer.six | pdfplumber | markitdown | pymupdf4llm | opendataloader-pdf |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 14쪽 논문 | 38.5 ms, 13 MiB | 3배 느림, 138 MiB | 22배 느림, 42 MiB | 46배 느림, 202 MiB | 42배 느림, 125 MiB | 101배 느림, 402 MiB | 9배 느림, 298 MiB |
| 50쪽 서식 | 131 ms, 11 MiB | 2배 느림, 160 MiB | 18배 느림, 44 MiB | 48배 느림, 616 MiB | 36배 느림, 112 MiB | 191배 느림, 547 MiB | 8배 느림, 884 MiB |
| 352쪽 책 | 242 ms, 21 MiB | 3배 느림, 170 MiB | 19배 느림, 46 MiB | 65배 느림, 1428 MiB | 51배 느림, 113 MiB | 169배 느림, 598 MiB | 9배 느림, 1167 MiB |
| 526쪽 생성 문서 | 907 ms, 40 MiB | 4배 느림, 165 MiB | 64배 느림, 94 MiB | 95배 느림, 4494 MiB | 실패 | 85배 느림, 397 MiB | 25배 느림, 3058 MiB |

18개 파일 전체(markitdown은 526쪽 파일에서 실패해 17개)의 기하 평균으로 보면 다른 도구는 pdf.js 4.1배, opendataloader-pdf 9.2배, pdfminer.six 25배, pdfplumber 43배, markitdown 45배, pymupdf4llm 169배 느립니다. 새 프로세스로 한 쪽짜리 파일을 바꾸면 pdfleaf는 2~8 ms, 다른 도구는 런타임을 띄우고 라이브러리를 불러오느라 86 ms~3.2초가 걸립니다. 최대 메모리는 모든 파일에서 pdfleaf가 가장 적습니다.

opendataloader-bench의 문서 200개에 대한 품질입니다. 점수는 이 벤치마크의 설명대로 다시 만든 지표로 매겼습니다.

| 도구 | 종합 | NID | TEDS | MHS | 제목 F1 | 목록 F1 | 표 칸 F1 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| pdfleaf | 0.866 | 0.929 | 0.827 | 0.841 | 0.874 | 0.561 | 0.688 |
| pymupdf4llm | 0.859 | 0.944 | 0.779 | 0.854 | 0.888 | 0.608 | 0.697 |
| opendataloader-pdf | 0.713 | 0.943 | 0.444 | 0.754 | 0.791 | 0.642 | 0.423 |
| markitdown | 0.334 | 0.874 | 0.127 | 0.000 | 0.000 | 0.323 | 0.026 |
| pdf.js | 0.304 | 0.913 | 0.000 | 0.000 | 0.000 | 0.000 | 0.000 |
| pdfminer.six | 0.302 | 0.906 | 0.000 | 0.000 | 0.000 | 0.000 | 0.000 |
| pdfplumber | 0.292 | 0.876 | 0.000 | 0.000 | 0.000 | 0.000 | 0.000 |

종합 점수와 표 구조 점수(TEDS)는 pdfleaf가 가장 높고, 글 순서(NID), 제목, 목록, 표 칸은 pymupdf4llm이나 opendataloader-pdf보다 낮습니다. 글만 뽑는 도구는 애초에 구조 점수가 0입니다. 구조를 알고 만든 문서 18개에 대한 문서별 점수는 [bench/results.md](https://github.com/mathbook3948/pdfleaf/blob/main/bench/results.md)에 있습니다.

각 도구는 버전을 고정하고 공식 문서의 사용법대로 불렀습니다. 모든 숫자는 한 컴퓨터에서 한 번 돌린 결과이니 배수는 참고로만 보세요. 버전, 방법, 한계는 [bench/README.md](https://github.com/mathbook3948/pdfleaf/blob/main/bench/README.md)에 있고, `python3 bench/run.py`로 다시 돌릴 수 있습니다. 도구마다 내놓는 결과가 다르니 속도는 품질과 함께 보세요.

## 라이선스

다음 두 라이선스 중 원하는 쪽을 골라 쓸 수 있습니다.

- Apache License, Version 2.0 ([LICENSE-APACHE](https://github.com/mathbook3948/pdfleaf/blob/main/LICENSE-APACHE))
- MIT license ([LICENSE-MIT](https://github.com/mathbook3948/pdfleaf/blob/main/LICENSE-MIT))

따로 밝히지 않는 한, pdfleaf에 넣으려고 보낸 기여는 Apache-2.0 라이선스의 정의에 따라 추가 조건 없이 위 두 라이선스로 제공됩니다.
