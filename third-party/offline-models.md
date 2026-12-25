# Offline model attribution

IsleCue uses OPUS-MT Marian models trained by the University of Helsinki NLP group and packaged as ONNX by Xenova. Pinned exported files are unchanged; the application normalizes tokenizer metadata in memory when loading.

- English → Russian: [export revision e050376](https://huggingface.co/Xenova/opus-mt-en-ru/tree/e050376e960175e8ddc5cff85025dc8436cddd68). The [Helsinki-NLP original model card](https://huggingface.co/Helsinki-NLP/opus-mt-en-ru) declares Apache-2.0 as of 2026-12-25.
- Russian → English: [export revision afe8c6c](https://huggingface.co/Xenova/opus-mt-ru-en/tree/afe8c6c738ec81b6d033fd8f44f9678a639a7c67). The [Helsinki-NLP original model card](https://huggingface.co/Helsinki-NLP/opus-mt-ru-en) declares CC BY 4.0 as of 2026-12-25.

The pinned Xenova model metadata did not contain a separate license declaration at the time of checking. Preserve attribution to both the original authors and the converter; the original model licenses are included under `models/`. Confirm the applicable conversion/redistribution terms before publishing a binary release containing these model files, especially if the upstream license history differs. This source repository does not contain the actual model weights.

See [OPUS-MT](https://github.com/Helsinki-NLP/Opus-MT) for model and training information. Neither original model provider endorses IsleCue.
