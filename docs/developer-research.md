# Spring 개발자가 프로젝트 생성 후에 겪는 문제

2026-12-24 기준으로 공개 질문, Spring 팀의 이슈 답변, 도구 문서와 실제 Initializr 응답을 비교했다. 공개 사례는 불편이 발생하는 맥락을 보여준다. 사용자 비율이나 지불 의사를 측정한 자료는 아니다. 특히 생성기 제작자의 홍보 글과 실제 사용자의 문제 보고를 구분했다.

## 어떤 개발자가 어디에서 막히는가

| 상황 | 관찰한 문제와 현재 대안 | SpringKit에서 검증할 가설 |
| --- | --- | --- |
| 첫 프로젝트를 만든 뒤 기능을 추가할 때 | [Azure 의존성을 뒤늦게 추가하는 질문](https://stackoverflow.com/questions/67570992/)과 [빌드 설정 복사 요청](https://github.com/spring-io/initializr/issues/249)에서 생성 결과를 다시 열어 복사하는 과정이 드러난다. [IntelliJ Add Starters](https://www.jetbrains.com/help/idea/spring-boot.html)는 이미 기존 프로젝트를 지원한다. | IDE를 떠나지 않는 개발자에게는 이점이 작다. 터미널에서 변경 범위를 먼저 보고 한 건씩 적용하는 흐름을 검증한다. |
| 오래된 서비스 유지보수 | [Boot 2.x 선택 불가](https://stackoverflow.com/questions/77538583/)와 [Cloud 연동 실패](https://stackoverflow.com/questions/63785906/)는 별개 문제다. 생성 서비스가 지원하는 범위와 기존 빌드의 호환성은 다르다. | 오프라인 조회를 보장한다. 지원 종료 버전을 최신 버전으로 바꿔서 추천하지 않는다. BOM과 플러그인 변경이 필요한 요청은 별도 검토한다. |
| 여러 모듈을 관리하는 팀 | [멀티 모듈 요청과 구조 논의](https://github.com/spring-io/initializr/issues/663)에서 단일 모듈과 모듈 분리 요구가 공존한다. | 루트를 일괄 수정하지 않는다. 현재 디렉터리에서 시작하고 향후 모듈 선택과 팀 기본값을 별도로 검증한다. |
| 로컬 DB와 캐시가 필요한 개발자 | [Spring Boot 개발 서비스](https://docs.spring.io/spring-boot/reference/features/dev-services.html)는 Compose와 서비스 연결을 지원한다. [Elasticsearch 이미지 문제](https://github.com/spring-io/start.spring.io/issues/2151)처럼 파일이 있어도 연동이 실패할 수 있다. | 기존 Compose 설정 감지와 연결 확인을 우선한다. 새 파일 생성은 기존 파일이 없을 때만 제안한다. |
| 컨테이너 이미지를 만들려는 개발자 | [Dockerfile 선택 요청에 대한 Spring 팀 답변](https://github.com/spring-io/start.spring.io/issues/2252)은 Buildpacks를 권한다. 로컬 DB 기동과 앱 이미지 제작은 다른 작업이다. | Maven과 Gradle의 이미지 빌드 명령을 먼저 안내하고 직접 작성한 Dockerfile이 필요한 경우를 수집한다. |
| 반복적인 관리 API를 만드는 개발자 | [CRUD 생성기 제작 사례](https://www.reddit.com/r/SpringBoot/comments/1u2flue/)와 [Bootify의 엔티티별 선택](https://bootify.io/frontend/spring-boot-crud-generator.html)이 있다. [Spring 팀 답변](https://github.com/spring-io/initializr/issues/1816)은 애플리케이션 코드 생성을 범위 밖으로 둔다. | 단일 엔티티 기준으로 DTO, 검증, 테스트와 패키지 구조를 선택하게 한다. 공개 API 자동 노출과 사용자 코드 덮어쓰기는 피한다. 실제 수요 강도는 추가 확인이 필요하다. |
| 개인 서버 운영자 | [VPS에서 Linux 직접 실행과 Compose 사이의 고민](https://www.reddit.com/r/SpringBoot/comments/1lbal4n)과 [배포 시간 문제](https://www.reddit.com/r/SpringBoot/comments/1xet155/)가 있다. | 대상 환경, 배포 시간과 복구 절차를 먼저 확인한다. 개인 PC에서 SpringKit을 배포하는 과정과 생성한 앱을 서버에 올리는 과정은 별개다. |

## 직접 확인한 차이

[의존성 조회](https://start.spring.io/dependencies?bootVersion=3.5.0)는 Boot 3.5.0에 HTTP 400을 반환했고 당시 최소 버전은 4.0.0이었다. [4.2.1 조회](https://start.spring.io/dependencies?bootVersion=4.2.1)에서 web은 spring-boot-starter-webmvc로 매핑됐다. [실제 생성 요청](https://start.spring.io/starter.zip?type=gradle-project-kotlin&bootVersion=4.2.1&dependencies=web,data-jpa,postgresql,docker-compose)을 Maven과 Gradle 두 DSL로 비교했다. webmvc 테스트 스타터도 추가됐고 Docker Compose에는 Gradle developmentOnly 또는 Maven runtime과 optional이 쓰였다. API의 scope만 복사하면 생성 결과와 달라진다. 버전 지원 범위는 바뀔 수 있다.

## 구현 순서와 검증 기준

1. 기존 프로젝트 분석과 의존성 편집을 묶는다. 세 빌드 형식에서 직접 선언을 확인하고, 변경 전후 비교로 지정한 선언 외의 내용이 보존되는지 검사한다. 첫 단계는 좌표를 아는 사용자 대상이다. 초보자용 ID 검색은 같은 버전의 생성 결과와 비교해 테스트 의존성, BOM, 플러그인까지 설명할 수 있을 때 확장한다.
2. 로컬 Docker 환경을 준비한다. PostgreSQL과 Redis 각각에서 빈 프로젝트, 기존 Compose, 포트 충돌, Docker 미실행을 검증한다. 기존 볼륨과 설정을 보존한다.
3. CRUD 생성은 Java와 Kotlin 팀에 같은 엔티티를 제시하고 실제로 유지하는 파일과 다시 작성하는 파일을 비교한다. 재실행 시 사용자 코드 보존과 생성된 테스트 통과를 확인한다.
4. 서버 운영은 배포 계획을 출력하는 단계부터 시작한다. 대상 호스트와 비밀값 처리 방식을 정한 뒤 격리된 환경에서 헬스 체크 실패와 이전 이미지 복귀를 검증한다.

순서는 공통으로 필요한 작업, 기존 도구와의 중복, 잘못 적용했을 때의 영향으로 정했다. 다음 사용자 조사에서는 IDE 사용자와 터미널 사용자에게 같은 기존 서비스에 스타터를 추가하도록 요청한다. 완료 시간, 잘못 수정한 파일 수, 빌드 성공 여부를 비교한다. 좌표를 찾는 시간이 가장 크면 Docker보다 ID 검색을 앞당긴다.
