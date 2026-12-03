------------------------------- MODULE FuzzInput -------------------------------

EXTENDS Integers, Sequences, FiniteSets, TLC

VARIABLE
  (*
    @type: Set(Seq(Set(Bool)));
  *)
  var0

VARIABLE
  (*
    @type: Int;
  *)
  step

(*
  @type: (() => Bool);
*)
Init ==
  var0
      \in { {<<{TRUE}, {FALSE}>>},
        { <<{TRUE}>>, <<{FALSE}>> },
        { <<{TRUE}>>, <<{FALSE}>> },
        { <<{TRUE}>>, <<{FALSE}>> },
        { <<{TRUE}>>, <<{FALSE}>> },
        { <<{TRUE}>>, <<{FALSE}>> } }
    /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((\E actionParam2 \in { (LET (*
          @type: ((Set(Seq(<<Bool>>))) => <<Set(Seq(Bool))>>);
        *)
        LocalOp4(parameter3) == <<{ <<TRUE>>, <<FALSE>> }>>
        IN
        <<{ <<TRUE>>, <<FALSE>> }>>),
        <<{ <<TRUE>>, <<FALSE>> }>>,
        <<{ <<TRUE>>, <<FALSE>> }>>,
        <<{ <<TRUE>>, <<FALSE>> }>>,
        <<{ <<TRUE>>, <<FALSE>> }>>,
        <<{ <<TRUE>>, <<FALSE>> }>> }
        \union { <<{<<TRUE>>}>>, <<{<<FALSE>>}>> }:
        step < 5 /\ var0' = { <<{TRUE}>>, <<{FALSE}>> } /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv ==
  Head((CASE IF \A q1 \in { <<TRUE>>, <<FALSE>> }: FALSE THEN FALSE ELSE FALSE
      -> <<TRUE, FALSE>>))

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
Prop ==
  (IF <<[field0 |-> TRUE], [field0 |-> FALSE]>>
    \in { <<[field0 |-> TRUE]>>, <<[field0 |-> FALSE]>> }
  THEN <<"">>
  ELSE <<"">>)[
    1
  ]
    /= ""

(*
  @type: (() => Bool);
*)
Liveness == Fairness => Prop

================================================================================
