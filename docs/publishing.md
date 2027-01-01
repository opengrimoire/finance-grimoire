# Publishing

This page is for the maintainer. It explains how to sign the shared data, put it on GitHub, and repair mistakes. [Architecture](architecture.md#signing) explains the design, and [Data pipeline](data-pipeline.md) explains how the files are made.

Only a person makes keys, types their passwords and uploads data. An agent or an automatic job never does it.

## What goes where

| Part | Place | Who can read it |
| --- | --- | --- |
| Main key, `main.pem` | Two USB sticks, never on a computer | Only you |
| Publishing key, `publishing-1.pem` | The maintainer machine | Only you |
| Roots, `1.root.json` and later ones | The page, both USB sticks, and the newest one in every build of the app | Everybody |
| Data files | One release for each batch in the data repository | Everybody |
| Signed list, `metadata/` and `targets/` | The page of the data repository | Everybody |

The main key only says which publishing key is right. The publishing key signs the list. Each key has its own password with at least 12 characters. A password is never a part of a command, and the terminal does not show it while you type.

## Before each session

Run the commands of this page with Bash, from the folder of the app repository. Set these names first, in every new terminal:

```sh
DATA="$(cd pipeline && uv run --locked python -I run.py folder)"
KEYS="$HOME/finance-grimoire-keys"
PAGE="$HOME/finance-grimoire-data"
REPOSITORY="opengrimoire/finance-grimoire-data"
cargo build --release --locked -p fg-publish
TOOL="$(cargo metadata --format-version 1 --no-deps --locked | jq -r .target_directory)/release/fg-publish"
```

You need `gh`, `jq` and a GitHub login that can write to the data repository. If the data repository gets another name, change `data/source.toml` too.

## Rehearse

```sh
pnpm run data:rehearse
```

This command makes throwaway keys, signs the published files with them, and serves everything on this device with the same paths as GitHub. It prints the command that starts the app with this server. `pnpm run data:rehearse --app` starts the app itself. Nothing leaves the device, and no release of the app accepts these keys.

The keys and the signed page are in the folder `rehearsal` of the data. Delete that folder to start again.

## First time

### 1. Make the publishing key

On the maintainer machine:

```sh
mkdir -m 700 "$KEYS"
"$TOOL" new-key "$KEYS/publishing-1.pem"
```

The command also writes the public half, `publishing-1.public.json`. This key needs no copy. If you lose it, the main key names a new one.

### 2. Make the main key and the first root

Use a computer that has a screen, this repository and the built tool. Put in two empty USB sticks. Copy `publishing-1.public.json` to the first one. Then **turn off the network** of that computer, check that its date is right, and set the folders of the sticks:

```sh
STICK_1="/media/$USER/KEY1"
STICK_2="/media/$USER/KEY2"
```

Make the key directly on the first stick. Then sign the first root:

```sh
"$TOOL" new-key "$STICK_1/main.pem"
"$TOOL" root data "$STICK_1/roots" "$STICK_1/main.pem" "$STICK_1/publishing-1.public.json"
```

Copy everything to the second stick, and check the copy:

```sh
cp -r "$STICK_1/." "$STICK_2/"
sync
diff -r "$STICK_1" "$STICK_2" && echo "Both sticks are equal"
```

Test the password now: the `root` command above asked for it, so it works if that command wrote `roots/1.root.json`. Write the password on paper. Keep the two sticks in two different places, and the paper in neither of them. Copy only `roots/1.root.json` to the folder of the app repository, take out both sticks, and turn the network on again.

**Never copy `main.pem` to a disk.** If you lose both sticks or the password, nobody can replace the publishing key. Then every user needs a new version of the app with a new root.

### 3. Put the root into the app

A release build takes the root from the file that `FG_TRUSTED_ROOT` names. The root is public, so commit it in the app repository as `data/root.json`:

```sh
cp 1.root.json data/root.json
FG_TRUSTED_ROOT=data/root.json pnpm --dir apps/client tauri build
```

### 4. Create the data repository

```sh
gh repo create "$REPOSITORY" --public --description "Signed data of Finance Grimoire"
git init --initial-branch=main "$PAGE"
git -C "$PAGE" remote add origin "https://github.com/$REPOSITORY.git"
mkdir "$PAGE/metadata"
cp data/root.json "$PAGE/metadata/1.root.json"
touch "$PAGE/.nojekyll"
git -C "$PAGE" add .nojekyll metadata
git -C "$PAGE" commit -m "chore: add the first root"
git -C "$PAGE" push -u origin main
```

`.nojekyll` tells GitHub to serve the files as they are. Then open the settings of the repository on the website:

1. In **Pages**, choose **Deploy from a branch**, the branch `main` and the folder `/ (root)`.
2. In **General**, under **Releases**, turn on **Enable release immutability**. After that, GitHub does not let anybody change the files of a published release.
3. In **Rules**, add a rule for `main` that blocks force pushes and deletions.

Now publish the first batch, as the next section explains.

## Publish a batch

The order matters. The data files come first and the list comes last, so the app never sees a list with files that do not exist.

**1. Build and check the data.** The last lines name the new batch, for example `batch-1`:

```sh
pnpm run data:build
BATCH=batch-1
```

**2. Upload the data files** as a draft, and publish the draft when it is complete:

```sh
gh release create "$BATCH" "$DATA/published/$BATCH"/* --repo "$REPOSITORY" --draft --title "$BATCH" --notes "Data files of Finance Grimoire. The app checks them against its signed list."
gh release edit "$BATCH" --repo "$REPOSITORY" --draft=false
```

**3. Compare the public files** with the local ones. The command downloads all of them and names each file that is missing or different:

```sh
"$TOOL" verify-files data "$DATA/published" "$PAGE"
```

**4. Sign the list.** The command checks everything again and shows a summary. Read it, and type the password only if you expect every line:

```sh
"$TOOL" sign data "$DATA/companies" "$DATA/published" "$PAGE" "$KEYS/publishing-1.pem"
```

**5. Upload the list,** and compare it after some minutes, because GitHub needs time to show a new page:

```sh
git -C "$PAGE" add metadata targets
git -C "$PAGE" commit -m "chore: publish a new list"
git -C "$PAGE" push
"$TOOL" verify-page data "$PAGE"
```

**6. Look at it in the app.** Open the app, download a company and open a number of a new filing.

Never delete a file of `metadata/` or `targets/`. An app with an old root needs every `root.json` in between, and an undo needs the old lists.

## Renew the list

A list is valid for 90 days and a root for three years. `data/publishing.toml` has both numbers. After that, the app shows a notice and keeps the data that it has. To renew a list, sign it again before the date, also without new filings. Do steps 4 and 5 of [Publish a batch](#publish-a-batch). The summary says "this only renews the date".

To renew the root, do [Replace the publishing key](#replace-the-publishing-key) with the same public half. Skip the new key, and sign the list again only if its date is near.

## Undo a bad batch

An app never goes back to an older list, so an undo is a new list with a higher version. Find the version of the last good list. The file names in `metadata/` start with the version, and each publication is one commit:

```sh
git -C "$PAGE" log --stat -- metadata
GOOD=1
```

Go back to its catalog. Then sign, and accept that filings disappear:

```sh
"$TOOL" undo "$DATA/published" "$PAGE" "$GOOD"
"$TOOL" sign --withdraw data "$DATA/companies" "$DATA/published" "$PAGE" "$KEYS/publishing-1.pem"
```

The summary names each withdrawn filing and each batch that every device removes. Upload the list as in step 5 of [Publish a batch](#publish-a-batch). Each app removes the bad batch after it reads the new list. If the company then has no batch left, and the list still has the company, the app downloads the good batch again.

- `sign` compares only numbers that no list had before, so an undo works also while the pipeline gives other numbers. If you changed the rules in `data/` after the last list, it compares every company. Then correct the cause and run `pnpm run data:build` first.
- **Proposed:** `sign` also takes a Mexican company. The SEC reads no report of the CNBV, so such a company is compared only with itself, or its years are also compared with the annual reports that it sends to the SEC. The summary names each company of both kinds before you approve. See "Data of Scriptorium" in the [data pipeline](data-pipeline.md).
- The release of the bad batch can stay, because no list names it. Its number is never used again.
- An undo changes only the catalog. The rules for companies, measures and splits stay the newest ones. To go back with a rule, correct the file in `data/` and build again.
- After you correct the cause, run `pnpm run data:build`. The withdrawn filings go into a new batch.

## Replace the publishing key

Do this when the publishing key is lost, or when somebody else could have it. If somebody else could have it, also change the password of your GitHub account and look at the commits and releases of the data repository.

**1. Make a new publishing key** on the maintainer machine. Use the next number:

```sh
"$TOOL" new-key "$KEYS/publishing-2.pem"
```

**2. Sign the next root** with the main key. Use the same computer and steps as for the first root: copy `publishing-2.public.json` to the first stick, turn off the network, check the date, and set `STICK_1` and `STICK_2`. Then:

```sh
"$TOOL" root data "$STICK_1/roots" "$STICK_1/main.pem" "$STICK_1/publishing-2.public.json"
cp -r "$STICK_1/." "$STICK_2/"
sync
diff -r "$STICK_1" "$STICK_2" && echo "Both sticks are equal"
```

The command writes `roots/2.root.json`. Copy only this file to the folder of the app repository, and take out the sticks.

**3. Put the root on the page, and sign the list with the new key.** Both go up together:

```sh
cp 2.root.json "$PAGE/metadata/"
"$TOOL" sign data "$DATA/companies" "$DATA/published" "$PAGE" "$KEYS/publishing-2.pem"
git -C "$PAGE" add metadata targets
git -C "$PAGE" commit -m "chore: replace the publishing key"
git -C "$PAGE" push
"$TOOL" verify-page data "$PAGE"
```

From then on, an app that reads the new root refuses everything that the old key signs.

**4. Use the new root in the next release** of the app:

```sh
cp 2.root.json data/root.json
```

Older versions of the app still work, because they follow the roots one by one. Delete the old publishing key.

## Replace the main key

The app trusts only the main key of its own root. If the main key is lost or stolen, make a new main key and a new first root, as in [First time](#first-time), and use a new data repository. Then release a new version of the app with the new root. Tell the users to install it, because older versions cannot follow.
