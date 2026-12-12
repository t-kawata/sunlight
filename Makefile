# ═══════════════════════════════════════════════
#  設定
# ═══════════════════════════════════════════════

# バージョンの唯一の情報源。バージョン番号が書かれるのはこのファイルだけ。
VERSION_FILE := VERSION.json

# VERSION.json を書き戻すときの整形。既存の体裁（2 スペース + 末尾改行）を保つ。
JSON_INDENT := 2

.PHONY: next-version
.PHONY: commit commit-for-force push push-force pull master branch commit-branch push-branch merge-master-to-branch test-push
.PHONY: install-context-mode update-context-mode
.PHONY: list-tickets list-px-tickets

list-tickets:
	node .claude/scripts/tickets/list-phases-and-tickets.js Tickets.json

list-px-tickets:
	node .claude/scripts/tickets/list-phases-and-tickets.js Tickets.json | grep PX

install-context-mode:
ifeq ($(OS),Windows_NT)
		npx @anthropic-ai/claude-code plugin marketplace list 2>&1 | findstr "context-mode" >nul || \
			npx @anthropic-ai/claude-code plugin marketplace add mksglu/context-mode
		npx @anthropic-ai/claude-code plugin install context-mode@context-mode
else
		@if ! claude plugin marketplace list 2>&1 | grep -q "context-mode"; then \
			echo "Adding context-mode marketplace..."; \
			claude plugin marketplace add mksglu/context-mode; \
		fi
		claude plugin install context-mode@context-mode
endif

update-context-mode:
ifeq ($(OS),Windows_NT)
		npx @anthropic-ai/claude-code plugin marketplace update context-mode
else
		claude plugin marketplace update context-mode
endif

# ═══════════════════════════════════════════════
#  バージョン
# ═══════════════════════════════════════════════

# VERSION.json の "version" の値を標準出力に出す。
#
# grep ではなく node で "version" キーを読むのは、JSON を意味として解釈するため。
# 文字列の見た目が一致するだけの別箇所を拾わない。
#
# この define は「シェルコマンドを返す」ものであって「値を返す」ものではない。
# 呼び出し側は必ず $$( ... ) で受けてシェル変数に入れる。ファイルの内容が
# make のテキストに溶け込むと、内容次第でシェルに再解釈されてしまうため、
# 値は常にシェル変数として運ぶ。
define read_version
node -p "JSON.parse(require('fs').readFileSync('$(VERSION_FILE)','utf8')).version"
endef

# バージョン繰り上げの唯一の実装。VERSION.json を読み、パッチを 1 つ進めた
# バージョンを標準出力に出す。
#
# W.x.y の形でなければ stderr に理由を出して終了コード 1 で止まる。
# $(shell) は失敗を握り潰すため、壊れた VERSION.json が空バージョンのまま
# コミットに乗る事故をここで防ぐ。
#
# 桁上げ: パッチが 1000 になったら 0 に戻してマイナーを進め、
# マイナーが 1000 になったら 0 に戻してメジャーを進める。
#
# next-version（表示）と commit（書き戻し）はどちらもこの define を展開する。
# 繰り上げ規則が 1 箇所しかないため、「表示された番号」と「実際に書き込まれる
# 番号」がずれる余地が構造上存在しない。
define bump_patch
v="$$($(call read_version))"; \
echo "$$v" | grep -qE '^[0-9]+\.[0-9]+\.[0-9]+$$' || { \
	echo "[ABORT] $(VERSION_FILE) does not hold a valid version (found: '$$v'), expected W.x.y such as 0.0.1" >&2; \
	exit 1; \
}; \
V1=$$(echo "$$v" | cut -d. -f1); \
V2=$$(echo "$$v" | cut -d. -f2); \
V3=$$(echo "$$v" | cut -d. -f3); \
V3=$$((V3 + 1)); \
if [ $$V3 -gt 999 ]; then V3=0; V2=$$((V2 + 1)); fi; \
if [ $$V2 -gt 999 ]; then V2=0; V1=$$((V1 + 1)); fi; \
echo "$$V1.$$V2.$$V3"
endef

# 次のバージョン番号を表示する（例: 0.0.1 -> v0.0.2）。
# push 前にリリースノートへ載せる番号を知りたいときに使う。VERSION.json は書き換えない。
next-version:
	@V=$$($(call bump_patch)) || exit 1; \
	echo "v$$V"

# ═══════════════════════════════════════════════
#  commit / push / pull
# ═══════════════════════════════════════════════

# master 以外での誤操作を防ぐ。commit と commit-for-force が共有する。
# $(1) は呼び出し元のターゲット名で、利用者に正しい再実行コマンドを示すために使う。
define require_master_branch
@BRANCH=$$(git rev-parse --abbrev-ref HEAD); \
if [ "$$BRANCH" != "master" ]; then \
	echo ""; \
	echo "============================================================"; \
	echo "[ABORT] Current branch is '$$BRANCH', not 'master'."; \
	echo "Run 'git checkout master' first, then try 'make $(1)' again."; \
	echo "============================================================"; \
	exit 1; \
fi
endef

# バージョンを 1 つ進めて VERSION.json に書き戻し、全変更をステージして
# コミットする。commit（通常）と commit-for-force（force push 用）が共有する
# 唯一の実装で、両者の違いはコミット前のリモート検査だけに閉じ込める。
#
# バージョン更新が、それが指す作業と同じコミットに乗るようにするため、
# ステージングまでをここで行う。OLD_VERSION と繰り上げは同じファイルを
# 同じ手順で読む。書き戻しはこの後の node 一箇所だけなので、ログの番号と
# 書き込む番号は一致する。
#
# コミットメッセージは PUSH_MSG > msg > v<new version> の優先順。
define bump_version_and_commit
@OLD_VERSION="$$($(call read_version))"; \
NEW_VERSION=$$($(call bump_patch)) || exit 1; \
echo "Updating version: $$OLD_VERSION -> $$NEW_VERSION"; \
node -e "const fs=require('fs');const file='$(VERSION_FILE)';const json=JSON.parse(fs.readFileSync(file,'utf8'));json.version='$$NEW_VERSION';fs.writeFileSync(file,JSON.stringify(json,null,$(JSON_INDENT))+'\n');"; \
git add .; \
if [ -n "$$PUSH_MSG" ]; then \
	echo "$$PUSH_MSG" | git commit -F -; \
elif [ -n "$(msg)" ]; then \
	git commit -m "$(msg)"; \
else \
	git commit -m "v$$NEW_VERSION"; \
fi
endef

commit:
	@echo "=== commit: Checking remote status ==="
	$(call require_master_branch,commit)
	git fetch origin master
	@if git log HEAD..origin/master --oneline | grep -q .; then \
		echo ""; \
		echo "============================================================"; \
		echo "[ABORT] Remote has new changes that are not merged yet."; \
		echo "Run 'make pull' first, then try 'make commit' again."; \
		echo "============================================================"; \
		exit 1; \
	fi
	$(call bump_version_and_commit)

# force push 用のコミット。リモートが進んでいても中断しない。
# push-force の目的はリモートの内容をローカルで置き換えることなので、
# 通常 commit の「リモートに未マージの変更がある」ガードはこの目的と矛盾する。
# 一方、master 上であることとバージョンを進めてコミットすることは通常 commit と共通。
commit-for-force:
	@echo "=== commit-for-force: Preparing commit for force push ==="
	$(call require_master_branch,commit-for-force)
	$(call bump_version_and_commit)

# The branch push was invoked from. Captured at parse time because the merge
# step switches to master before the cleanup step needs the original name.
PUSH_SOURCE_BRANCH := $(shell git rev-parse --abbrev-ref HEAD)

# On a non-master branch, merge the branch into local master first, then run the
# existing commit-and-push steps. The merge logic lives in scripts/git so it can
# be tested against isolated repositories. A conflict stops the run before any
# commit or push, leaving the work branch checked out.
#
# Each step is its own recipe line so `make -n` still prints the non-recursive
# steps instead of executing them as part of a `$(MAKE)` line.
push:
	@if [ "$(PUSH_SOURCE_BRANCH)" != "master" ]; then \
		scripts/git/require-branch-pushable.sh "$(PUSH_SOURCE_BRANCH)" || exit 1; \
	fi
	@if [ "$(PUSH_SOURCE_BRANCH)" != "master" ]; then \
		$(MAKE) --no-print-directory commit-branch || exit 1; \
	fi
	@if [ "$(PUSH_SOURCE_BRANCH)" != "master" ]; then \
		scripts/git/prepare-push-master.sh "$(PUSH_SOURCE_BRANCH)" || exit 1; \
	fi
	@$(MAKE) --no-print-directory commit
	bash setup-sunlight.sh
	git push origin master
	@if [ "$(PUSH_SOURCE_BRANCH)" != "master" ]; then \
		scripts/git/delete-merged-branch.sh "$(PUSH_SOURCE_BRANCH)" || exit 1; \
	fi

push-force: commit-for-force
	git push -f origin master

# Behaviour tests for the branch-to-master merge flow that push runs before its
# existing commit-and-push steps. They build isolated repositories and drive the
# real Makefile and scripts, so they do not touch this working tree.
test-push:
	node --test tests/git/push-master.test.cjs

pull:
	@echo "=== pull: Force-sync to remote master (local changes discarded) ==="
	@# 自己修復: rebase 中断 / detached HEAD から master に復帰
	@git rebase --abort 2>/dev/null; true
	git checkout master 2>/dev/null || git checkout --force master
	git fetch origin master
	git reset --hard origin/master

# ═══════════════════════════════════════════════
#  branch operations（master 以外での作業用）
# ═══════════════════════════════════════════════

master:
	@echo "=== master: Switching to master branch ==="
	git checkout master

# name 省略時は since-YYYYMMDDhhmmss（実行時刻）でブランチを作成する。
branch:
	@NAME="$(name)"; \
	if [ -z "$$NAME" ]; then \
		NAME="since-$$(date +%Y%m%d%H%M%S)"; \
		echo "=== branch: name omitted, using '$$NAME' ==="; \
	fi; \
	EXISTS_LOCAL=$$(git branch --list "$$NAME"); \
	EXISTS_REMOTE=$$(git ls-remote --heads origin "$$NAME" 2>/dev/null | grep -q . && echo 1 || echo 0); \
	if [ -n "$$EXISTS_LOCAL" ] || [ "$$EXISTS_REMOTE" = "1" ]; then \
		echo "=== branch: Branch '$$NAME' already exists, deleting... ==="; \
		if [ -n "$$EXISTS_LOCAL" ]; then \
			if [ "$$(git rev-parse --abbrev-ref HEAD)" = "$$NAME" ]; then \
				git checkout master; \
			fi; \
			git branch -D "$$NAME"; \
		fi; \
		if [ "$$EXISTS_REMOTE" = "1" ]; then \
			git push --delete origin "$$NAME"; \
		fi; \
		echo "=== branch: Deleted existing '$$NAME' ==="; \
	fi; \
	git checkout -b "$$NAME"

# 作業ブランチのコミット。バージョンは進めず、どのバージョン上での作業かを
# メッセージに刻むだけにする（バージョンは master の commit だけが進める）。
#
# ステージに何も無ければコミットせず正常終了する。push-branch が
# commit-branch を経由するため、ここで失敗すると「コミット済みのブランチを
# push できない」ことになる。
commit-branch:
	@BRANCH=$$(git rev-parse --abbrev-ref HEAD); \
	if [ "$$BRANCH" = "master" ]; then \
		echo ""; \
		echo "============================================================"; \
		echo "[ABORT] Current branch is 'master'. Use 'make commit' for master."; \
		echo "============================================================"; \
		exit 1; \
	fi; \
	git add .; \
	if git diff --cached --quiet; then \
		echo "=== commit-branch: Nothing staged on '$$BRANCH', skipping commit ==="; \
		exit 0; \
	fi; \
	VERSION="$$($(call read_version))"; \
	PREFIX="Branch $$BRANCH commit on v$$VERSION"; \
	if [ -n "$$PUSH_MSG" ]; then \
		{ echo "$$PREFIX"; echo ""; echo "$$PUSH_MSG"; } | git commit -F -; \
	elif [ -n "$(msg)" ]; then \
		git commit -m "$$PREFIX" -m "$(msg)"; \
	else \
		git commit -m "$$PREFIX"; \
	fi

push-branch: commit-branch
	@BRANCH=$$(git rev-parse --abbrev-ref HEAD); \
	if [ "$$BRANCH" = "master" ]; then \
		echo ""; \
		echo "============================================================"; \
		echo "[ABORT] Current branch is 'master'. Use 'make push' for master."; \
		echo "============================================================"; \
		exit 1; \
	fi; \
	echo "=== push-branch: Pushing $$BRANCH to origin ==="; \
	git push origin "$$BRANCH"

# 最新の origin/master を対象ブランチへ取り込む。
#
# 取り込み前に git merge-tree でメモリ上だけのマージを行い、コンフリクトが
# あればローカルの master も対象ブランチも一切変更せず停止する。
# （git merge-tree --write-tree は git 2.38 以降が必要。）
#
# 作業ツリーがクリーンであることを要求するのは、master と対象ブランチを
# 行き来する checkout で未コミットの変更を失わないため。
# BRANCH 省略時は現在チェックアウト中のブランチを対象にする。
merge-master-to-branch:
	@BRANCH="$(BRANCH)"; \
	if [ -z "$$BRANCH" ]; then \
		BRANCH="$$(git rev-parse --abbrev-ref HEAD)"; \
	fi; \
	if [ -z "$$BRANCH" ] || [ "$$BRANCH" = "master" ]; then \
		echo ""; \
		echo "============================================================"; \
		echo "[ABORT] Target branch must be a non-master branch."; \
		echo "Run 'make merge-master-to-branch BRANCH=<branch>'."; \
		echo "============================================================"; \
		exit 1; \
	fi; \
	if ! git diff-index --quiet HEAD --; then \
		echo ""; \
		echo "============================================================"; \
		echo "[ABORT] Working tree has uncommitted changes."; \
		echo "Commit or stash them first."; \
		echo "============================================================"; \
		exit 1; \
	fi; \
	echo "=== merge-master-to-branch: Fetching origin/master ==="; \
	git fetch origin master || exit 1; \
	echo "=== merge-master-to-branch: Checking conflicts between origin/master and $$BRANCH ==="; \
	if ! git merge-tree --write-tree origin/master "$$BRANCH" >/dev/null 2>&1; then \
		echo ""; \
		echo "============================================================"; \
		echo "[ABORT] Conflicts detected. Nothing was merged."; \
		echo "============================================================"; \
		git merge-tree --write-tree origin/master "$$BRANCH" || true; \
		exit 1; \
	fi; \
	echo "=== merge-master-to-branch: Updating local master ==="; \
	git checkout master || exit 1; \
	git pull --ff-only origin master || exit 1; \
	echo "=== merge-master-to-branch: Merging master into $$BRANCH ==="; \
	git checkout "$$BRANCH" || exit 1; \
	git merge --no-edit master || exit 1; \
	echo "=== merge-master-to-branch: Done: master merged into $$BRANCH ==="

order:
	node .claude/scripts/workspacify-order/run.mjs ${SEED}

tree:
	node .claude/scripts/educe-sequences/rail/text.mjs GaiaSekkeiShiyousho_v32-sequences.json --tree

tree-id:
	node .claude/scripts/educe-sequences/rail/text.mjs GaiaSekkeiShiyousho_v32-sequences.json --tree --id ${ID}

all-rfc-checklist-baks:
	fd -t f -s '^(CheckList|RFC)\..*\.bak\.md$$' .

rm-all-rfc-checklist-baks:
	fd -t f -s '^(CheckList|RFC)\..*\.bak\.md$$' . -X rm --

gif:
	node .claude/scripts/conver/draw-progress-gif.js -t .

delete-claude-jsonl:
	node .claude/scripts/conver/delete-claude-jsonls.js -y -t .

clean-since-branches:
	@git for-each-ref --format='%(refname:lstrip=2)' refs/heads | grep '^since-' | while IFS= read -r branch; do git branch -D -- "$$branch"; done

calc-monthly-icods:
	node .claude/scripts/conver/calc-monthly-icods.js -t .
