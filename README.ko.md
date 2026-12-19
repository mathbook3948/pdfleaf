# pdfleaf

[![CI](https://github.com/mathbook3948/pdfleaf/actions/workflows/check.yml/badge.svg)](https://github.com/mathbook3948/pdfleaf/actions/workflows/check.yml)
[![Crates.io](https://img.shields.io/crates/v/pdfleaf.svg)](https://crates.io/crates/pdfleaf)
[![Documentation](https://docs.rs/pdfleaf/badge.svg)](https://docs.rs/pdfleaf)
[![License](https://img.shields.io/crates/l/pdfleaf)](#라이선스)

[English](README.md) | 한국어

PDF를 사람이 읽는 순서대로 Markdown으로 바꿔 주는 순수 Rust 라이브러리입니다.

검색 인덱스나 언어 모델에 PDF를 넣어야 하는 프로그램을 위해 만들었습니다. 제목, 목록, 표 같은 구조를 살린 Markdown을 페이지마다 돌려주고, 텍스트는 파일에 그려진 순서가 아니라 사람이 읽는 순서로 나옵니다. `Document`의 메서드 네 개만 알면 되고, 긴 파일은 필요한 페이지만 골라 읽을 수 있으며, 다른 PDF 라이브러리에 의존하지 않습니다.

실제로 출판된 논문의 첫 페이지와, pdfleaf가 이를 변환한 Markdown을 손대지 않고 그대로 보여 드립니다.

<table>
<tr>
<th>입력 PDF</th>
<th>pdfleaf 출력</th>
</tr>
<tr>
<td width="440" valign="top"><img src="https://raw.githubusercontent.com/mathbook3948/pdfleaf/main/.github/assets/tidyverse-page-1.png" alt="논문 Welcome to the Tidyverse의 첫 페이지. 왼쪽 사이드바에는 DOI, 링크, 편집자, 라이선스가 있고, 오른쪽에는 제목, 저자, 소속, Summary 섹션이 있습니다" width="420"></td>
<td width="420" valign="top">

<!-- page 1 -->

**DOI:** [10.21105/joss.01686][1]

Software

- [Review][2]
- [Repository][3]
- [Archive][4]

**Editor:** [Karthik Ram][5] **Reviewers:**

- [@ldecicco-USGS][6]
- [@jeffreyhanson][7]

**Submitted:** 09 August 2019 **Published:** 21 November 2019

License

Authors of papers retain copyright and release the work under a Creative Commons Attribution 4.0 International License ([CC-BY][8]).

# Welcome to the Tidyverse

**Hadley Wickham**<sup>1</sup>**, Mara Averick**<sup>1</sup>**, Jennifer Bryan**<sup>1</sup>**, Winston Chang**<sup>1</sup>**, Lucy D’Agostino McGowan**<sup>8</sup>**, Romain François**<sup>1</sup>**, Garrett Grolemund**<sup>1</sup>**, Alex Hayes**<sup>12</sup>**, Lionel Henry**<sup>1</sup>**, Jim Hester**<sup>1</sup>**, Max Kuhn**<sup>1</sup>**, Thomas Lin Pedersen**<sup>1</sup>**, Evan Miller**<sup>13</sup>**, Stephan Milton Bache**<sup>3</sup>**, Kirill Müller**<sup>2</sup>**, Jeroen Ooms**<sup>14</sup>**, David Robinson**<sup>5</sup>**, Dana Paige Seidel**<sup>10</sup>**, Vitalie Spinu**<sup>4</sup>**, Kohske Takahashi**<sup>9</sup>**, Davis Vaughan**<sup>1</sup>**, Claus Wilke**<sup>6</sup>**, Kara Woo**<sup>7</sup>**, and Hiroaki Yutani**<sup>11</sup>

**1** RStudio **2** cynkra **3** Redbubble **4** Erasmus University Rotterdam **5** Flatiron Health **6** Department of Integrative Biology, The University of Texas at Austin **7** Sage Bionetworks **8** Department of Biostatistics, Johns Hopkins Bloomberg School of Public Health **9** Chukyo University, Japan **10** Department of Environmental Science, Policy, & Management, University of California, Berkeley **11** LINE Corporation **12** University of Wisconsin, Madison **13** None **14** University of California, Berkeley

## Summary

At a high level, the tidyverse is a language for solving data science challenges with R code. Its primary goal is to facilitate a conversation between a human and a computer about data. Less abstractly, the tidyverse is a collection of R packages that share a high-level design philosophy and low-level grammar and data structures, so that learning one package makes it easier to learn the next.

The tidyverse encompasses the repeated tasks at the heart of every data science project: data import, tidying, manipulation, visualisation, and programming. We expect that almost every project will use multiple domain-specific packages outside of the tidyverse: our goal is to provide tooling for the most common challenges; not to solve every possible problem. Notably, the tidyverse doesn’t include tools for statistical modelling or communication. These toolkits are critical for data science, but are so large that they merit separate treatment. The tidyverse package allows users to install all tidyverse packages with a single command.

There are a number of projects that are similar in scope to the tidyverse. The closest is perhaps Bioconductor (Gentleman et al., 2004; Huber et al., 2015), which provides an ecosystem of packages that support the analysis of high-throughput genomic data. The tidyverse has similar goals to R itself, but any comparison to the R Project (R Core Team, 2019) is fundamentally challenging as the tidyverse is written in R, and relies on R for its infrastructure; there is no tidyverse without R! That said, the biggest difference is in priorities: base R is highly focussed on stability, whereas the tidyverse will make breaking changes in the search for better interfaces. Another closely related project is data.table (Dowle & Srinivasan, 2019), which provides tools roughly equivalent to the combination of dplyr, tidyr, tibble, and readr. data.table prioritises

Wickham et al., (2019). Welcome to the Tidyverse. *Journal of Open Source Software*, 4(43), 1686. [https://doi.org/10.21105/joss.01686][1]

1

[1]: https://doi.org/10.21105/joss.01686
[2]: https://github.com/openjournals/joss-reviews/issues/1686
[3]: http://github.com/tidyverse/tidyverse
[4]: https://doi.org/10.5281/zenodo.3547813
[5]: http://karthik.io/
[6]: https://github.com/ldecicco-USGS
[7]: https://github.com/jeffreyhanson
[8]: http://creativecommons.org/licenses/by/4.0/

</td>
</tr>
</table>

논문은 Wickham 외, "Welcome to the Tidyverse", Journal of Open Source Software, 2019([doi:10.21105/joss.01686](https://doi.org/10.21105/joss.01686))이고, [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) 라이선스를 따릅니다. 여기서는 첫 페이지를 그림으로, 그 옆에 pdfleaf의 변환 결과를 보여 드립니다. 파일과 이 예시를 다시 만드는 스크립트는 [.github/assets](https://github.com/mathbook3948/pdfleaf/tree/main/.github/assets)에 있습니다.

## 설치

```bash
cargo add pdfleaf
```

Rust 1.100 이상이 필요합니다. 저장소를 클론하면 명령줄 예제로 바로 써 볼 수 있습니다.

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

`Document::markdown`에는 0부터 시작하는 페이지 범위를 넘깁니다. 제목 수준은 문서 전체를 기준으로 정하기 때문에 어느 범위로 읽어도 같은 페이지에는 같은 제목 수준이 붙습니다. 이를 위해 처음 일부를 읽을 때 전체 페이지를 한 번 훑고, 그 뒤로는 읽는 범위만큼만 시간이 듭니다.

```rust
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let bytes = std::fs::read("report.pdf")?;
    let document = pdfleaf::Document::from_bytes(bytes)?;
    let first_three = document.markdown(0..3)?;
    let from_the_fifth = document.markdown(4..)?;
    Ok(())
}
```

결과는 문자열 하나이고, 각 페이지는 1부터 세는 `<!-- page N -->` 주석으로 시작합니다. 아래는 테두리가 있는 표가 들어간 테스트 파일(`crates/pdfleaf/tests/fixtures/bordered-table-with-colspan-header.pdf`)을 실제로 변환한 결과입니다.

```markdown
<!-- page 1 -->

Before the table.

<table>
<tr><th colspan="2">Fruit prices</th><th>Unit</th></tr>
<tr><td>Apple</td><td>1.20</td><td>kg</td></tr>
<tr><td>Pear</td><td>2.50</td><td>kg</td></tr>
</table>

After the table.
```

공개 API는 `Document`(`open`, `from_bytes`, `page_count`, `markdown`)와 `Error`, `ErrorKind`, `Result`가 전부입니다.

## 지원하는 것

- 단순(simple) 폰트, Type 3 폰트, 복합(composite) 폰트의 텍스트. 유니코드 매핑이 없는 폰트는 임베드된 폰트 파일로 읽고, 임베드되지 않은 CJK 폰트는 한중일 문자 컬렉션과 레거시 CMap으로 읽습니다.
- 다단, 사이드바, 캡션이 섞인 페이지의 읽기 순서. 세로쓰기는 오른쪽 열부터 한 열씩 읽습니다.
- 표. 테두리가 있는 표와, 테두리가 없는 표를 열을 맞춰 놓은 텍스트에서 찾아 GitHub 표로 만듭니다. 행이나 열을 병합한 셀이 있는 표는 GitHub 표가 병합을 나타낼 수 없어 HTML 표로 만듭니다.
- 문서 전체를 기준으로 정한 제목 수준, 중첩된 글머리 기호 목록과 번호 목록(라틴 문자, 전각, 원문자, 한자 숫자), 굵게와 기울임, 웹, 메일, FTP 링크, 그리고 `[^n]` 형식의 각주.
- 위첨자와 아래첨자(`<sup>`, `<sub>`).
- 페이지 번호와 반복되는 헤더, 푸터. 여러 페이지를 함께 읽을 때만 걸러 냅니다. 한 페이지만 봐서는 무엇이 반복되는지 알 수 없기 때문입니다.
- 선택적 콘텐츠(레이어). 기본으로 숨겨진 레이어의 텍스트와 선은 뺍니다.
- 빈 사용자 암호로 열리는 암호화 파일(40~128비트 RC4, AES-128, AES-256).

## 선택 기능: OCR

스캔한 페이지는 텍스트를 찍은 그림이라 기본으로는 텍스트가 나오지 않습니다. `ocr` 기능을 켜고 빌드하면 [ocrleaf](https://crates.io/crates/ocrleaf) 크레이트로 페이지에 그려진 이미지의 텍스트를 읽습니다. 기본으로는 꺼져 있고, 끄면 관련 의존성도 빌드하지 않습니다.

```bash
cargo add pdfleaf --features ocr
```

API는 그대로이고, 스캔한 페이지에서 나오는 결과만 달라집니다. 압축하지 않은 샘플과 Flate, LZW, 런 렝스 샘플(그레이, RGB, CMYK, ICC 기반, 인덱스 색 공간), 스텐실 마스크, CCITT Group 3, Group 4 팩스 이미지, JBIG2 이미지, JPEG 이미지(그레이, RGB, CMYK), JPEG 2000 이미지를 읽습니다. 이미지 객체로 그린 것과 인라인 이미지 모두 읽습니다. 고해상도 스캔의 JPEG 2000 이미지는 해상도를 낮춰 디코딩하므로 600 dpi 페이지는 300 dpi로 읽습니다. 스캐너가 한 페이지를 띠 여러 개로 나눠 쌓은 인라인 이미지는 이미지 하나로 읽습니다. 보이지 않는 텍스트 레이어처럼 페이지가 직접 그린 텍스트 위에 놓인 단어는 뺍니다. 요청한 범위의 페이지만 읽고, 이미지 객체는 문서마다 한 번씩만 읽습니다. ocrleaf를 넣으면 바이너리가 7 MB쯤 커집니다.

## 오류와 한도

모든 호출은 `pdfleaf::Result`를 반환하고, `Error::kind`로 `ErrorKind`를 확인할 수 있습니다.

| 종류 | 의미 |
| --- | --- |
| `Io` | 디스크에서 파일을 읽지 못했습니다. |
| `NotPdf` | PDF 헤더도, PDF 객체도 없습니다. |
| `Damaged` | 꼭 필요한 부분이 손상됐고, 대신 쓸 데이터도 없습니다. |
| `Encrypted` | pdfleaf가 열 수 없는 방식으로 암호화됐거나 암호가 필요합니다. |
| `Unsupported` | 꼭 필요한 부분에 pdfleaf가 지원하지 않는 기능을 씁니다. |
| `PageOutOfRange` | 페이지 인덱스가 마지막 페이지를 넘었습니다. |
| `LimitExceeded` | 메모리, 페이지 내용, 중첩 깊이가 한도를 넘습니다. |

`ErrorKind`는 `#[non_exhaustive]`이므로 `match`할 때 와일드카드 패턴을 꼭 넣어 주세요.

손상된 파일도 읽을 수 있는 데까지는 읽습니다. 읽지 못한 페이지는 한도를 넘은 경우를 포함해 페이지 주석만 남고, `markdown`은 범위 안의 페이지를 하나도 읽지 못했을 때만 오류를 반환합니다. 이때는 첫 페이지의 오류이며, 한도 때문이었다면 `ErrorKind::LimitExceeded`입니다.

pdfleaf는 출처를 알 수 없는 파일을 열어도 안전하도록 만들었습니다. 패닉하지 않게 설계했고 악의적인 파일과 손상된 파일로 테스트하고 있습니다. 파일에 적힌 값으로 크기가 정해지는 메모리 할당에는 모두 상한이 있습니다. 예를 들어 디코딩한 스트림 하나는 128 MiB, 한 페이지의 스트림 전체는 512 MiB를 넘을 수 없고, 객체 중첩은 64단계, 상호 참조 테이블의 객체 수는 800만 개까지입니다. 한도를 넘는 파일은 메모리를 다 쓰는 대신 오류를 내거나 해당 페이지만 건너뜁니다.

## 기여와 보안

기여는 언제나 환영합니다. 개발 환경 준비, 검사, 커밋 규칙은 [CONTRIBUTING.md](https://github.com/mathbook3948/pdfleaf/blob/main/.github/CONTRIBUTING.md)에 있습니다. 설계 결정은 [docs](https://github.com/mathbook3948/pdfleaf/blob/main/docs/README.md), 변경 내역은 [CHANGELOG](https://github.com/mathbook3948/pdfleaf/blob/main/CHANGELOG.md)에서 볼 수 있습니다.

pdfleaf가 패닉하거나, 멈추거나, 메모리를 다 쓰게 만드는 파일을 발견했다면 공개 이슈 대신 [SECURITY.md](https://github.com/mathbook3948/pdfleaf/blob/main/.github/SECURITY.md)에 안내된 대로 [비공개 취약점 제보](https://github.com/mathbook3948/pdfleaf/security/advisories/new)를 이용해 주세요.

## 성능

한 대의 머신(Xeon 2.3 GHz 4코어, 메모리 15.7 GiB)에서 측정했습니다. 시간은 한 프로세스에서 워밍업 후 파일 하나를 변환하는 데 걸린 시간이고, 메모리는 파일을 한 번만 변환하는 별도 프로세스의 최대 사용량입니다.

| 입력 | pdfleaf | pdf.js | pdfminer.six | pdfplumber | markitdown | pymupdf4llm | opendataloader-pdf |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 14페이지 논문 | 38.5 ms, 13 MiB | 3배 느림, 138 MiB | 22배 느림, 42 MiB | 46배 느림, 202 MiB | 42배 느림, 125 MiB | 101배 느림, 402 MiB | 9배 느림, 298 MiB |
| 50페이지 서식 | 131 ms, 11 MiB | 2배 느림, 160 MiB | 18배 느림, 44 MiB | 48배 느림, 616 MiB | 36배 느림, 112 MiB | 191배 느림, 547 MiB | 8배 느림, 884 MiB |
| 352페이지 책 | 242 ms, 21 MiB | 3배 느림, 170 MiB | 19배 느림, 46 MiB | 65배 느림, 1428 MiB | 51배 느림, 113 MiB | 169배 느림, 598 MiB | 9배 느림, 1167 MiB |
| 526페이지 생성 문서 | 907 ms, 40 MiB | 4배 느림, 165 MiB | 64배 느림, 94 MiB | 95배 느림, 4494 MiB | 실패 | 85배 느림, 397 MiB | 25배 느림, 3058 MiB |

측정한 파일 18개 전체의 기하 평균으로 보면 다른 도구들은 pdfleaf보다 pdf.js 4.1배, opendataloader-pdf 9.2배, pdfminer.six 25배, pdfplumber 43배, markitdown 45배(526페이지 파일에서 실패해 17개 기준), pymupdf4llm 169배 느립니다. 프로세스를 새로 띄워 한 페이지짜리 파일을 변환하면 pdfleaf는 2~8 ms, 런타임과 라이브러리를 먼저 불러와야 하는 다른 도구들은 86 ms~3.2초가 걸립니다. 최대 메모리 사용량은 모든 파일에서 pdfleaf가 가장 적습니다.

다음은 opendataloader-bench의 문서 200개로 잰 변환 품질입니다. 점수는 벤치마크 설명을 바탕으로 다시 구현한 지표로 계산했습니다.

| 도구 | 종합 | NID | TEDS | MHS | 제목 F1 | 목록 F1 | 표 칸 F1 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| pdfleaf | 0.866 | 0.929 | 0.827 | 0.841 | 0.874 | 0.561 | 0.688 |
| pymupdf4llm | 0.859 | 0.944 | 0.779 | 0.854 | 0.888 | 0.608 | 0.697 |
| opendataloader-pdf | 0.713 | 0.943 | 0.444 | 0.754 | 0.791 | 0.642 | 0.423 |
| markitdown | 0.334 | 0.874 | 0.127 | 0.000 | 0.000 | 0.323 | 0.026 |
| pdf.js | 0.304 | 0.913 | 0.000 | 0.000 | 0.000 | 0.000 | 0.000 |
| pdfminer.six | 0.302 | 0.906 | 0.000 | 0.000 | 0.000 | 0.000 | 0.000 |
| pdfplumber | 0.292 | 0.876 | 0.000 | 0.000 | 0.000 | 0.000 | 0.000 |

pdfleaf는 종합 점수와 표 구조 점수(TEDS)가 가장 높고, 읽기 순서(NID), 제목, 목록, 표 셀 점수는 pymupdf4llm이나 opendataloader-pdf보다 낮습니다. 텍스트만 추출하는 도구들은 구조 점수가 처음부터 0입니다. 구조를 알고 만든 문서 18개의 문서별 점수는 [bench/results.md](https://github.com/mathbook3948/pdfleaf/blob/main/bench/results.md)에 있습니다.

모든 도구는 버전을 고정하고 문서에 나온 방법으로 호출했습니다. 수치는 한 머신에서 한 번 실행한 결과이니 배수는 참고용으로 봐 주세요. 버전, 측정 방법, 한계는 [bench/README.md](https://github.com/mathbook3948/pdfleaf/blob/main/bench/README.md)에 있고, `python3 bench/run.py`로 직접 다시 돌려 볼 수 있습니다. 도구마다 출력하는 내용이 다르므로 속도는 품질과 함께 보는 것이 좋습니다.

## 라이선스

다음 두 라이선스 중 원하는 쪽을 골라 쓸 수 있습니다.

- Apache License, Version 2.0 ([LICENSE-APACHE](https://github.com/mathbook3948/pdfleaf/blob/main/LICENSE-APACHE))
- MIT license ([LICENSE-MIT](https://github.com/mathbook3948/pdfleaf/blob/main/LICENSE-MIT))

따로 밝히지 않는 한, pdfleaf에 넣으려고 보낸 기여는 Apache-2.0 라이선스의 정의에 따라 추가 조건 없이 위 두 라이선스로 제공됩니다.
