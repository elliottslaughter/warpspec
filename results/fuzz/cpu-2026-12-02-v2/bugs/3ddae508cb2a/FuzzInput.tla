------------------------------- MODULE FuzzInput -------------------------------

EXTENDS Integers, Sequences, FiniteSets, TLC

VARIABLE
  (*
    @type: Int;
  *)
  var0

VARIABLE
  (*
    @type: Bool;
  *)
  var1

VARIABLE
  (*
    @type: Int;
  *)
  step

(*
  @type: ((Bool, MODEL) => Bool);
*)
Act6(actionArg4, actionArg5) == var1' = FALSE

(*
  @type: (() => Bool);
*)
Init ==
  var0 \in (IF FALSE THEN { 1, 2, 3 } ELSE { 1, 2, 3 }) \intersect { 1, 2, 3 }
    /\ var1 = FALSE
    /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((\E actionParam7 \in UNION {{
        (var1):
          mapped8 \in { "1", "2", "3" },
          mapped9 \in { <<TRUE>>, <<FALSE>> }
      }}:
        step < 5
          /\ var0' = 1
          /\ UNCHANGED var1
          /\ step' = step + 1))
    \/ UNCHANGED (<<var0, var1, step>>)

(*
  @type: (() => Bool);
*)
Inv ==
  Head(<<
    [ indexedArg2 \in {TRUE} |-> <<TRUE>> ], [
      indexedArg3 \in {FALSE} |->
        <<FALSE>>
    ]
  >>[
    var0
  ][
    var1
  ])

(*
  @type: (() => Bool);
*)
Fairness == TRUE

(*
  @type: (() => Bool);
*)
Spec == Init /\ []([Next]_(<<var0, var1, step>>)) /\ Fairness

(*
  @type: (() => Bool);
*)
Prop == <>(var1 ~> <>(FALSE ~> var1))

(*
  @type: (() => Bool);
*)
Liveness == Fairness => Prop

================================================================================
