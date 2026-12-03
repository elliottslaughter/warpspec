------------------------------- MODULE FuzzInput -------------------------------

EXTENDS Integers, Sequences, FiniteSets, TLC

VARIABLE
  (*
    @type: Bool;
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
      \in (IF (TRUE) \/ (CASE (FALSE <=> FALSE) <=> FALSE -> FALSE)
      THEN [field5 |-> { TRUE, FALSE }]
      ELSE [field5 |-> { TRUE, FALSE }])[
        "field5"
      ]
    /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((\E actionParam7 \in { ((CHOOSE bound8 \in { (Len((Tail((IF [
            <<>> EXCEPT
              ![0 ^ Len(<<(SubSeq(<<<<<<TRUE>>>>>>[1], 1, 1))[1], <<TRUE>>>>[1])] =
                1
          ][
            1
          ]
            < 1
            => FALSE
          THEN <<1, 2>>
          ELSE <<1, 2>>))))),
          1,
          1,
          1,
          1,
          1,
          1 }
          \union { 1, 2, 3 }:
          var0)
          - 1),
        1,
        1,
        1 }
        \intersect { 1, 2, 3 }:
        step < 5 /\ var0' = FALSE /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv ==
  step
    > (LET (*
      @type: (() => Bool);
    *)
    LocalOp1 ==
      (LET (*
        @type: (() => { field0: Bool, field1: Bool, field2: Int, field3: Int, field4: (Seq(Int) -> <<Bool>>) });
      *)
      LocalOp2 ==
        LET (*
          @type: (() => { field0: Bool, field1: Bool, field2: Int, field3: Int, field4: (Seq(Int) -> <<Bool>>) });
        *)
        LocalOp3 ==
          [field0 |-> var0,
            field1 |-> FALSE,
            field2 |-> 1,
            field3 |-> step,
            field4 |-> [ terminalArg4 \in { <<1>>, <<2>>, <<3>> } |-> <<var0>> ]]
        IN
        [field0 |-> FALSE,
          field1 |-> var0,
          field2 |-> 1,
          field3 |-> step,
          field4 |-> [ terminalArg5 \in { <<1>>, <<2>>, <<3>> } |-> <<FALSE>> ]]
      IN
      [field0 |-> var0,
        field1 |-> FALSE,
        field2 |-> 1,
        field3 |-> step,
        field4 |-> [ terminalArg6 \in { <<1>>, <<2>>, <<3>> } |-> <<var0>> ]])[
        "field0"
      ]
    IN
    1)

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
