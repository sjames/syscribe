Describe a handheld flashlight where it is used: a person switches it on, it emits light, and whatever it is pointed at reflects that light.

Two kinds of value are exchanged: the on/off cmd (the switch command) and light. The command passes through an on/off cmd interface that sends a command out; light passes through a light interface that sends light out.

The scene, the context, is a one-off arrangement of three participants, none an instance of a reusable type: the user (the person holding the flashlight), the flashlight, and the reflecting source (the surface it is aimed at). The user has an on/off cmd interface. The flashlight has the mirror image of it, receiving the command, plus a light interface sending light. The reflecting source has the mirror image of the light interface, receiving light. In the context, a link named user to flashlight joins the user's command interface to the flashlight's.

Illuminate region is a one-off activity of three steps, in order: send on/off cmd outputs a command; produce directed light takes that command in and outputs light; reflect light takes light in. The on/off cmd flow carries the command from the first step to the second, the light flow carries light from the second to the third. User, flashlight and reflecting source all take part in it.
