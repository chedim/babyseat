# Sound events: the seat hears what is not speech (#1143; a later requirement, not built)

**Status: a requirement for the voice peer, scheduled after the speech path of `docs/voice-presence.md` works end to end.** Nothing in this page is built.
The operator's wording (2026-12-24): the seat should hear non-speech sounds (fans, beeps, music, barks, rain), and a sound classifier goes in front of the speech system, so speech is
activated when the audio is classified as speech.

## 1. What is required

1. **The seat knows what it hears.** Every window of microphone audio gets labels from an audio-event classifier (a model with a fixed label set that includes `Speech`, `Music`, `Dog`/`Bark`, `Rain`,
   `Beep`/`Alarm`, `Engine`/`Fan`, ...). A label above its confidence becomes data the seat reads, like an utterance does.
2. **Speech is gated by the classifier.** The speech path (voice-activity cut, Whisper, speaker fingerprint) runs only on audio the classifier labels `Speech`. Everything else is never sent to Whisper
   (which invents words on noise), and the CPU is idle during non-speech.
3. **Two gates, two jobs.** The classifier says whether speech is present in the window; the voice-activity detector keeps its job of saying exactly where the speech starts and stops.
4. **No audio kept**, as for speech: only the label, its confidence and the time are written.

## 1b. With several microphones: where the sound is (operator, 2026-12-24: "the bat thing")

A later requirement on top of section 1, needing a microphone array (two or more mics at known distances; the Legion has one today).

1. **Direction and approximate distance of every sound.** From the time and level differences of one sound reaching each mic, the peer gives each `Sound` (and each `Utterance`) a bearing and an
   approximate distance. The seat can then turn the face toward a voice, tell two speakers apart by where they are, and know that the bark came from the door.
2. **Echolocation as well** (operator, 2026-12-24): the seat may play a short chirp from its speaker and read the echoes at the mics: from the delays, how far the walls and objects are, and whether
   something moved since the last chirp. It is written as data like the rest. It needs a speaker and mics that can carry the chirp; an audible chirp is heard by people, so when it may chirp is the
   operator's setting (off until set).
   The chirp's band is chosen to be inaudible to the people and animals in the room: above about 20 kHz for people, and above the hearing of the room's pets (dogs and cats hear to roughly 45 to 80 kHz;
   figures from memory, to be checked) where the hardware allows. That needs audio at 96 kHz or more and a speaker and mic that carry ultrasound; the Legion's built-in ones probably stop near 20 kHz
   (not measured). Short and quiet chirps whatever the band.
3. **Not decided:** the array geometry, the chirp (band, length, how often), the accuracy that is good enough, and what the face does with a bearing. Each is measured on the real hardware before it is a number here.

## 2. The data (the shape, wire names to be fixed when built; with an array, also `bearing` and `distance`)

An entity `Sound:<n>` per event, written by the voice peer into its namespace: `label`, `confidence`, `at`, `duration_ms`, `level`. A run of the same label is one event that grows, not one per window.
The seat reads them like `Utterance`: a getter, never a poll; the face may react to them (a bark, a doorbell), and the addressee decision of `voice-presence.md` section 4 may use them as features.

## 3. What is hard (known before building)

- **The first word.** The classifier decides on windows of about a second; the cut must not clip the start of a phrase. The peer keeps a short rolling buffer and hands it to the speech path when `Speech` fires.
- **Mixed audio.** Speech over music or rain: the classifier gives several labels at once, so `Speech` fires; whether the transcript stays clean is measured, not assumed.
- **CPU next to the speech path** on the Legion; measured before it is switched on.
- **A model download**, with its licence read first, asked for by name, source and size before it is fetched.

## 4. How it will be tested

Functional, on recorded and generated audio: a clip of a bark yields a `Sound` with the bark label and no `Utterance`; a clip of speech yields an `Utterance` and the speech path ran; a clip of speech over music
yields both; silence yields nothing and the speech path never ran (counted by what the peer wrote, not by wording).
