------------------------------- MODULE FuzzInput -------------------------------

EXTENDS Integers, Sequences, FiniteSets, TLC

VARIABLE
  (*
    @type: <<Bool>>;
  *)
  var0

VARIABLE
  (*
    @type: Int;
  *)
  step

(*
  @type: (() => { field0: Set(Bool) });
*)
Op1 == [field0 |-> { TRUE, FALSE }]

(*
  @type: (() => Bool);
*)
Init ==
  var0
      \in UNION ({ { <<TRUE>>, <<FALSE>> },
        { <<TRUE>>, <<FALSE>> },
        { <<TRUE>>, <<FALSE>> } })
    /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((step < 5
        /\ var0'
          \in UNION (({ {<<TRUE>>}, {<<FALSE>>} }
            \intersect { {<<TRUE>>}, {<<FALSE>>} })
            \intersect { {<<TRUE>>}, {<<FALSE>>} })
        /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv ==
  <<<<"default_OF_MODEL", FALSE>>>>
    \in { <<<<"value1_OF_MODEL", TRUE>>>>, <<<<"value2_OF_MODEL", FALSE>>>> }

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
Prop == []IsFiniteSet({ TRUE, FALSE }) ~> FALSE

(*
  @type: (() => Bool);
*)
Liveness == Fairness => Prop

================================================================================
