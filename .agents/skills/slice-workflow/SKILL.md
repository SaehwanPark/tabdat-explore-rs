---
name: slice-workflow
description: 프로젝트의 구현·수정 슬라이스를 시작하고 마무리할 때 사용한다. 구독 사용량과 열린 이슈 확인, Draft PR, 진척 공유, 문서 동기화, 버전과 릴리즈, main 병합을 다룬다.
---

# 슬라이스 운영

## 시작 전

1. 사용자 지정이 없으면 브랜치 생성이나 Draft PR 개설 전 아래 사용량 규칙을 적용한다.
2. 열린 이슈를 먼저 완료 가능한 단위로 처리한다. 아래 명령이 성공하고 출력이 비어 있으면 열린 이슈가 없다.

   ```sh
   gh api --paginate 'repos/{owner}/{repo}/issues?state=open&per_page=100' --jq '.[] | select(.pull_request == null) | [.number,.title] | @tsv'
   ```

3. `git fetch origin main` 후 최신 `origin/main`에서 작업 브랜치를 만든다. 첫 비교 가능한 변경을 커밋하고 푸시한 뒤 `gh pr create --draft --base main`으로 범위, 의도, 접근 방식과 관련 이슈를 기록한다.

### 구독 사용량

- Codex는 저장소 루트에서 `python3 tools/slice_usage.py codex`로 **주간(168시간) 잔여량만** 확인한다. 5시간 사용량은 자동·수동으로 조회하지 않는다. 세션 정보가 없거나 응답에 포함돼도 무시하며 세션 리셋을 기다리지 않는다.
- Antigravity는 `python3 tools/slice_usage.py antigravity`로 주간 및 세션 잔여량을 확인한다.
- 월간 한도만 있는 Cursor는 조회와 정지 규칙을 건너뛴다.

마지막 줄을 따른다.

- `stop` — 주간 잔여량 5% 미만이면 종료한다. 다른 판단보다 우선한다.
- `continue` — 해당 공급자에 필요한 잔여량이 기준을 충족한다.
- `unknown` — 확인하지 못한 항목과 이유를 알린다. 누락값을 추정하지 않는다.
- `pause` (Antigravity 전용) — 세션 잔여량 10% 미만이면 진행 중에도 안전하게 일시 정지한다. 리셋 1분 후까지 목표와 모든 진행 프로세스(테스트 포함)를 멈추고 기다린다. 다시 조회해 기준 충족 후 재개한다.

스크립트 실행 실패나 JSON 미지원 시 수동 확인도 해당 공급자의 대상 기간으로 한정한다. Codex는 주간 수치만 필터링할 수 없으면 `unknown`으로 처리한다. Antigravity의 세션 리셋 시각이 누락되면 `codexbar --provider antigravity`, 이어서 `uvx --from ../ai-usage-monitor usage antigravity`로 보완한다.

## 구현과 완료

1. 검토 가능한 진척마다 커밋하고 푸시한다. 명세와 증거로 되돌리기 쉬운 결정을 내린다. 범위가 크게 달라지거나 필수 승인이 필요하면 해당 결정만 확인하고 독립 작업은 계속한다.
2. 영향을 받는 README, 명세, 제안서와 관련 문서를 실제 동작에 맞춘다. 문서만 바뀌면 링크·예제·주장을 확인하고 테스트와 수동 CI는 생략한다.
3. 코드·도구·런타임 데이터나 설정 변경은 [영향별 검증](../../../CONTRIBUTING.md#impact-scoped-testing)을 직접 수행한다. 필요에 따라 MCP 시뮬레이션, 리플레이, 브라우저를 사용한다. 막히면 대안을 시도한다.
4. 아래 기준으로 버전을 반영하고 푸시한다. PR 댓글에 결정과 가정, 변경점, 검증 결과와 미확인 범위, 필요한 재현 자료를 남긴다. 주관적 평가는 질문과 자료를 남겨 비동기로 넘기고 후속 문제는 이슈나 다음 슬라이스로 처리한다.
5. 실제 검증 결과와 GitHub 필수 체크로 완료를 판단한다. 검증 후 Draft를 해제한다. `gh pr view --json baseRefName,headRefOid,isDraft,mergeStateStatus,reviewDecision,statusCheckRollup`으로 대상과 요건을 확인한다. 대상이 `main`이고 요건을 충족하면 검증한 커밋으로 `gh pr merge --merge --match-head-commit "$(git rev-parse HEAD)"`을 실행한다.
6. `gh pr view <번호> --json state,mergeCommit`에서 병합을 확인하고 로컬과 원격 임시 브랜치를 삭제한다. 릴리즈가 필요하면 병합된 버전의 태그와 GitHub 릴리즈를 갱신한다.

## 버전 관리

현재 버전은 [VERSION](../../../VERSION)의 `a.b.c` 값이며, 시작값은 `0.0.0`이다.

| 완료한 변경 | 증가 규칙 |
| --- | --- |
| 코드베이스와 런타임 동작 모두 그대로 | 유지 |
| 수직 슬라이스 완료, 일반적인 버그 수정 | `c`를 1 증가 |
| 최종 사용자가 체감할 수 있는 유의미한 경험 변화 | `b`를 1 증가시키고 `c`를 0으로 초기화 |
| 메이저 릴리즈 | `a`를 1 증가시키고 `b`와 `c`를 0으로 초기화 |

한 번에 해당하는 가장 높은 자리를 갱신한다. 숫자 자체에 따른 자동 자리올림은 생략한다. 누적 변경의 영향이 상위 단계 기준에 이르면 그 자리를 올린다.
