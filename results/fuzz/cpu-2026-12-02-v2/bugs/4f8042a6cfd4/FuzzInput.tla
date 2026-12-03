------------------------------- MODULE FuzzInput -------------------------------

EXTENDS Integers, Sequences, FiniteSets, TLC

VARIABLE
  (*
    @type: MODEL;
  *)
  var0

VARIABLE
  (*
    @type: Int;
  *)
  step

(*
  @type: ((Seq(Int), MODEL) => Bool);
*)
Act3(actionArg1, actionArg2) ==
  var0' \in { actionArg2, var0, "default_OF_MODEL" }

(*
  @type: (() => Bool);
*)
Init ==
  var0
      = (LET (*@type: (() => MODEL); *) LocalOp4 == <<"default_OF_MODEL">>[1] IN
      "default_OF_MODEL")
    /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((step < 5
        /\ Act3((Tail([
          (CHOOSE bound5 \in CHOOSE bound6 \in <<
            { {<<<<1>>>>}, {<<<<2>>>>}, {<<<<3>>>>} }, <<
              [ indexedArg7 \in {TRUE} |-> TRUE ], [
                indexedArg8 \in {FALSE} |->
                  FALSE
              ]
            >>
          >>[
            1
          ]:
            FALSE:
            FALSE)[
            1
          ] EXCEPT
            ![1] = 1
        ])), "default_OF_MODEL")
        /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv == FALSE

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
  <>(<>(<>([](<>(LET (*@type: (() => Bool); *) LocalOp9 == FALSE IN FALSE)
    ~> FALSE))))

(*
  @type: (() => Bool);
*)
Liveness == Fairness => Prop

================================================================================
