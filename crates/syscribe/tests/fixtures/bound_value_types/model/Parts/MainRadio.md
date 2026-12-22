---
type: Part
name: MainRadio
typedBy: Parts::RadioDef
appliesWhen: Features::Radio
features:
  - name: channel
    redefines: RadioDef::channel
    typedBy: Types::Channel
    value: "{{Features::Radio.channel}}"
---

The main radio.
