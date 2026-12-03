------------------------------- MODULE FuzzInput -------------------------------

EXTENDS Integers, Sequences, FiniteSets, TLC

VARIABLE
  (*
    @type: Seq(Set(Bool));
  *)
  var0

VARIABLE
  (*
    @type: Int;
  *)
  step

(*
  @type: (({ field0: MODEL }) => Bool);
*)
Op2(parameter1) == FALSE

(*
  @type: (() => Bool);
*)
Init ==
  var0 = Append(<<{TRUE}, {FALSE}>>, { TRUE, FALSE }) \o <<{TRUE}, {FALSE}>>
    /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((\E actionParam5 \in { (LET (*
          @type: (() => <<Str>>);
        *)
        LocalOp6 == <<"">>
        IN
        "default_OF_MODEL"),
        "default_OF_MODEL" }:
        step < 5 /\ var0' = <<{TRUE}, {FALSE}>> /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv ==
  CHOOSE bound3 \in DOMAIN ([
    terminalArg4 \in { TRUE, FALSE } |->
      { "value1_OF_MODEL", "value2_OF_MODEL" }
  ]):
    bound3

(*
  @type: (() => Bool);
*)
Fairness == TRUE

(*
  @type: (() => Bool);
*)
Spec == Init /\ []([Next]_(<<var0, step>>)) /\ Fairness

(*
  @type: (() => Bool);
*)
Prop == TRUE

(*
  @type: (() => Bool);
*)
Liveness == Fairness => Prop

================================================================================
