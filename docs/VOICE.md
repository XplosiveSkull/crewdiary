# Voice dump 🎙

Speak it like you'd say it — *"movie night saturday 8pm"* — and it
lands in your plan, date and time parsed. Transcription is **local
only**; your audio never leaves your machine.

## Setup (once)

Any local transcriber works. crewdiary auto-detects `whisper`,
`whisper-cpp`, and `vosk-transcriber` on PATH, or set your own:

```sh
pip install openai-whisper        # or: brew install whisper-cpp
crewdiary voice status            # what's detected
crewdiary voice config --transcribe-cmd "whisper {file} --output_format txt"
```

The command must contain `{file}` and print the transcript (or write
`<name>.txt`). It runs without a shell, so filenames can't inject
commands. No transcriber yet? Voice notes are saved as pending and
crewdiary tells you exactly what's missing — nothing is uploaded to
a cloud transcriber, ever.

## Use

```sh
crewdiary dump --voice note.m4a          # one voice note -> plan
crewdiary voice add note.mp3             # same thing
```

## Phone flow (voice note -> synced folder -> plan)

1. Record a voice note on your phone into a synced folder
   (iCloud Drive / Google Drive / Syncthing — your choice).
2. On your computer: `crewdiary voice watch ~/voice-notes`
3. Each new audio file is transcribed, captured into the plan, and
   moved to `processed/` (failures to `failed/` — never deleted).

Multilingual speech: Whisper multilingual models handle many languages;
pick a model size your machine can run. Transcript quality is the
transcriber's — crewdiary shows you what it heard before the plan
entry, and the ledger keeps the transcript for audit.
