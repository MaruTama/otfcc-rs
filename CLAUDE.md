# CLAUDE.md

このリポジトリで作業するエージェント向けの決まりごとです。ここに書いたことは、
pstack などのプラグインの既定の進め方より優先します。

otfcc-rs は、フォントを JSON にダンプし（`otfccdump`）、JSON からフォントを
ビルドする（`otfccbuild`）ツールです。C の実装（otfcc）から移植したもので、
C の実装はもうリポジトリにありません。基準は `tests/golden` のチェックサムです。

## 言葉

- 返事、PR、issue、issue へのコメントは日本語で書く。
- コード、コードのコメント、コミットメッセージは英語で書く。

## 変更の進め方

- **動作が変わる修正は、それだけの PR にする。** 同じ目的の変更は 1 つの PR に
  まとめる。整理（動作が変わらないもの）と修正を混ぜない。混ぜると、出力が
  変わった理由を差分から追えなくなる。
- **動作を変えるときは、失敗するテストを先に書く。** 直す前に、そのテストが
  失敗することを実際に走らせて確かめる。安いテストがなさそうに見えても、まず
  CLI のテスト（`crates/otfcc-cli/tests/`）で書けないかを考える。
- **元の C 実装のバグは保たなくてよい。** 仕様（OpenType、Adobe の技術文書）と、
  ほかの実装（fontTools、HarfBuzz、FreeType）に合わせる。
- **ダンプは、人が読んで編集できる形にする。** バイト列をそのまま出すより、
  意味の分かる値にする。
- **見つけた不具合は issue にする。** 作業の範囲の外で見つけたものも、再現の
  手順を付けて起票する。確かめていないことは「未確認」と書く。
- **実装は自分で、このチェックアウトで書く。** pstack の手順書が「実装は
  サブエージェントに任せる」と言っていても（Feature は「必ず」と言う）、
  こちらが優先する。サブエージェントに任せるのは、調べる範囲が広いときだけ。
  別の worktree で動くサブエージェントには、ビルド済みのツールもコーパスも
  Python の環境もないので、`verify` スキルを走らせられない。
- **`/deslop` と `/no-comments` は使わない。** コメントの規則は
  `CODE_STYLE.md` にある。`// SAFETY:` のコメントは lint が求めているので、
  消すと clippy が落ちる。
- 幹のブランチは `master`（`main` ではない）。

## 確かめ方

テストが通るだけでは、確かめたことにならない。手順は `verify` スキル
（`.claude/skills/verify/`）にある。ここには決まりだけを書く。

- 変更のたびに、master と新しい版で、コーパスのダンプとビルドをバイト単位で
  比べる（`scripts/compare-builds.sh`。コーパスは `scripts/fetch-corpus.sh` で
  取る）。動作を変えていないなら、差は 0 件のはず。変えたなら、変わった
  フォントと変わり方を PR に書く。
- 動作を変えたら、外のツールでも確かめる。fontTools で読む、HarfBuzz で組む、
  FreeType で描く、のうち合うものを使う。往復（ダンプしてビルド）が一致する
  だけでは、読み書きの両方が同じように誤っている場合に気づけない。
- `tests/golden` を更新するのは、動作を変えた PR だけ。更新は次のコマンドで
  行い、変わった項目を PR に書く。チェックサムを手で書き換えない。
  `UPDATE_GOLDEN=1 cargo test --release --locked -p otfcc-cli --test golden --test log_output`
  （ダンプ、ビルドしたフォント、警告のログ。ワークスペース全体で走らせると、
  `tests/golden/dll-test.otf` が時刻だけ変わって書き換わる。）
  整理の PR で更新が要るなら、動作が変わっているので、止めて原因を調べる
  （`CODE_STYLE.md`）。
- 速さを変える作業でも、出力は変えない。`scripts/compare-builds.sh` の差が
  0 件であることを確かめる。
- コマンドが成功したかは、終了コードで確かめる。出力を消したり `tail` に
  つないだりした結果を「通った」と報告しない。
- 大きな入力を作るテストには `#[cfg_attr(miri, ignore = "...")]` を付ける。
  miri はインタプリタなので、そういうテストが 1 つあるとジョブが何十分も
  延びる。

変更の前に手元で走らせるもの:

```bash
cargo fmt --all -- --check
```

```bash
cargo clippy --workspace --release --all-targets --locked -- -D warnings
```

```bash
cargo test --workspace --release
```

```bash
cargo doc --workspace --no-deps --locked
```

## PR とマージ

クラウドのセッションでは GitHub の GraphQL が使えないので、`gh pr`、
`gh issue` などは動かない。PR も issue もマージも `gh api`（REST）で行う。

- PR のタイトルと本文は日本語。本文の見出しは、要るものだけを次の順に使う:
  「起きていたこと」「直したこと」「確認」「残る点」。pstack のどの手順書から
  PR を開くときも、サブエージェントが開くときも、この形にする（pstack の
  既定は英語の `type(scope): subject` と英語の見出し）。
  `gh api -X POST repos/OWNER/REPO/pulls -f title="題" -f head=BRANCH -f base=master -F body=@FILE`
- issue も同じく REST で作る:
  `gh api -X POST repos/OWNER/REPO/issues -f title="題" -F body=@FILE`
- レビュー役のサブエージェント（`/thermos` など）は、動作が変わる PR にだけ
  使う。文書、CI、整理だけの PR では使わない。
- **マージは、CI がすべて通ってから。マージの前に、必ず確認を取る。** 以前の
  承認は、次の PR には及ばない。無人で走らせているときも同じで、止まって待つ。
- spec-check、fuzz、miri は「参考扱い」で、失敗してもワークフローは通る。
  それでも、成功でないジョブがあればマージを止めて原因を調べる。その PR の
  せいではないと示せたときだけ、確認を取って進める。
- マージは squash。コミットの題は master の履歴に残るので、**英語**で付ける
  （PR の題は日本語のまま）。確かめた版の sha を指定する:
  `gh api -X PUT repos/OWNER/REPO/pulls/N/merge -f merge_method=squash -f sha=SHA -f commit_title="English subject (#N)"`
- pstack の Shipping の手順書は「クラウドでは何もマージしない」と言うが、
  ここでは `.agents/playbooks/otfcc-landing.md` の手順でマージする。
- macOS の CI は master への push でしか走らない。マージのあとに master の
  結果を見る。ランナー不足で取り消されていたら、そのワークフローだけの
  再実行を依頼する（API からは再実行できない）。

## リリース

ビルド済みのバイナリは、ワークフロー「Release binaries」
（`.github/workflows/release.yml`）が GitHub Releases に付ける。

- 版は `Cargo.toml` の `version`。タグは `v` を付けたもの（`v0.10.5`）。
  版を上げる PR は、`src/version.rs` と `tests/golden` も一緒に変える。
- 公開は、Actions の画面で「Release binaries」を master に対して手動で走らせ、
  「publish」にチェックを入れる。タグはワークフローが作る。同じタグがすでに
  あれば失敗するので、先に版を上げる。
- クラウドのセッションからは、タグの push も、ワークフローの手動の起動も
  できない。公開は人に依頼し、終わったらリリースのファイルと SHA-256 を確かめる。

## 承認が要るもの

- ソースを外部のモデルに送る検査（jevlint の外部モデル判定）は、実行のたびに
  承認を取る。

## 決まりと、それを守らせる仕組み

決まりは、文章より仕組みで守らせる。同じ指摘を 2 度受けたら、下の表の
「仕組み」を足せないかを先に考える。仕組みが「なし」の行は、読んで守るしかない。
「参考扱い」のジョブは、失敗してもワークフロー全体は通る（`continue-on-error`）。
マージの前に、ジョブごとの結果を自分で見る。

| 決まり | 仕組み |
| --- | --- |
| 書式、警告、`unwrap()` の禁止、`unsafe` の説明 | CI の rustfmt と clippy（`Cargo.toml` の `[workspace.lints]`） |
| 出力を変えない | `tests/golden` のチェックサム（CI の `cargo test`） |
| ダンプは UTF-8 の JSON | `golden.rs` がダンプごとに検査（CI） |
| ビルドしたフォントをほかのツールが読める | CI の spec-check（`scripts/spec-check.py`）。参考扱い |
| ビルドしたフォントが仕様の規則（入れ物、必須の表、`OS/2`、`loca`、`CFF ` の INDEX と Top DICT）を、元のフォントが守っているかぎり守る | `crates/otfcc-conform`。規則は `crates/otfcc-conform/tests/` が確かめ、CI の spec-check が `conformance/rules` として走らせる。参考扱い |
| otfcc-conform の規則の引用が、仕様の本文にある | `scripts/conform-coverage.py`（章を取得して照合し、無ければ終了コード 1。規則にしていない文と、`crates/otfcc-conform/coverage/` に「検査できない」と書いた文も数える）。ネットワークが要るので CI では走らない。規則を足したら手で走らせる |
| 壊れた入力で落ちない | CI の fuzz。参考扱い |
| miri のジョブを延ばさない | miri のジョブの制限時間 15 分。超えると止まる。参考扱い |
| `crates/` の変更でも CI が走る | ワークフローの `paths` |
| master とバイト単位で比べる | `scripts/compare-builds.sh`。走らせるのは人かエージェントで、CI にはない |
| コーパスが決めたとおりのファイルである | `scripts/fetch-corpus.sh` が SHA-256 を照合 |
| 確かめる準備ができている | `.claude/skills/verify/scripts/doctor.sh` |
| マージのしかた、PR の形、確かめる順番 | `.agents/playbooks/`（pstack の手順書への追記）。pstack の検査 `check-playbooks.mjs` は CI では走らない |
| 失敗するテストを先に書く | なし。PR の「確認」に、直す前の失敗の出力を書く |
| 動作が変わる修正はそれだけの PR にする | なし |
| マージの前に確認を取る | なし |
| 返事と PR は日本語 | なし |
| master のコミットの題は英語 | なし。マージのときに `commit_title` を付ける |
| コマンドの成否は終了コードで確かめる | なし |
| 見つけた不具合は issue にする | なし |
| C の実装のバグは保たない | なし |
| ダンプは人が読んで編集できる形にする | なし |
| 外部のモデルにソースを送る前に承認を取る | なし |
| macOS の CI が取り消されたら再実行を依頼する | なし |

## 関連する文書

- `CODE_STYLE.md`: 読みやすさの整理の規則。
- `.claude/skills/verify/`: 変更を本物のツールで確かめる手順。
- `.agents/playbooks/`: pstack の手順書に足す、このリポジトリの手順。
- `.claude/skills/opentype-spec-check/`: 仕様との照合の手順。
- `RUST_MIGRATION.md`: 移行の経緯。
