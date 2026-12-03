------------------------------- MODULE FuzzInput -------------------------------

EXTENDS Integers, Sequences, FiniteSets, TLC

VARIABLE
  (*
    @type: Set(MODEL);
  *)
  var0

VARIABLE
  (*
    @type: Str;
  *)
  var1

VARIABLE
  (*
    @type: Int;
  *)
  step

(*
  @type: (() => Seq(Seq(Set(MODEL))));
*)
Op2 == <<<<{"value1_OF_MODEL"}>>, <<{"value2_OF_MODEL"}>>>>

(*
  @type: (() => Bool);
*)
Init == var0 = {} /\ var1 = "" /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((step < 5
        /\ var0'
          \in {{ (CASE CASE Cardinality({ [field1 |-> 1,
                    field2 |-> [field0 |-> <<FALSE>>]][
                    "field1"
                  ],
                  1,
                  1,
                  1,
                  1 })
                  < 1
                  -> FALSE
                -> "default_OF_MODEL"),
            "default_OF_MODEL",
            "default_OF_MODEL",
            "default_OF_MODEL",
            "default_OF_MODEL",
            "default_OF_MODEL" }}
        /\ var1' = var1
        /\ step' = step + 1))
    \/ UNCHANGED (<<var0, var1, step>>)

(*
  @type: (() => Bool);
*)
Inv ==
  \E q3 \in (UNION (LET (*
    @type: ((Set(Set(Seq(Int))), Seq((Bool -> Bool))) => Set(Set(Int)));
  *)
  LocalOp6(parameter4, parameter5) == { {1}, {2}, {3} }
  IN
  { {1}, {2}, {3} }))
    \union { 1, 2, 3 }:
    FALSE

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
Prop == ~(FALSE ~> FALSE)

(*
  @type: (() => Bool);
*)
Liveness == Fairness => Prop

================================================================================
