------------------------------- MODULE FuzzInput -------------------------------

EXTENDS Integers, Sequences, FiniteSets, TLC

VARIABLE
  (*
    @type: Str;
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
  @type: (() => MODEL);
*)
Op2 ==
  (CHOOSE bound3 \in { <<"default_OF_MODEL">>,
    <<"default_OF_MODEL">>,
    <<"default_OF_MODEL">>,
    <<"default_OF_MODEL">> }:
    FALSE)[
    1
  ]

(*
  @type: (() => Bool);
*)
Act4 ==
  var1'
    \in (LET (*
      @type: (({ field0: (Set(Bool) -> Str) }) => Set(Bool));
    *)
    LocalOp6(parameter5) == { TRUE, FALSE }
    IN
    { TRUE, FALSE })

(*
  @type: (() => Bool);
*)
Init ==
  var0
      = (Append([ [field1 |-> <<"1", "2", "3">>]["field1"] EXCEPT ![1] = "" ], ""))[
        1
      ]
    /\ var1 = FALSE
    /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((\E actionParam7 \in { (SubSeq((Head((IF \E q8 \in {(IF [
          terminalArg9 \in { TRUE, FALSE } |->
            var1
        ]
          \notin { [ indexedArg10 \in {TRUE} |-> TRUE ],
            [ indexedArg11 \in {FALSE} |-> FALSE ] }
        THEN <<{ TRUE, FALSE }>>
        ELSE <<{ TRUE, FALSE }>>)}:
          FALSE
        THEN <<[field2 |-> <<TRUE>>], [field2 |-> <<FALSE>>]>>
        ELSE <<[field2 |-> <<TRUE>>], [field2 |-> <<FALSE>>]>>)))[
          "field2"
        ], 1, 1)),
        <<TRUE, FALSE>>,
        <<TRUE, FALSE>>,
        <<TRUE, FALSE>>,
        <<TRUE, FALSE>>,
        <<TRUE, FALSE>>,
        <<TRUE, FALSE>> }:
        step < 5
          /\ var0' = ""
          /\ UNCHANGED var1
          /\ step' = step + 1))
    \/ UNCHANGED (<<var0, var1, step>>)

(*
  @type: (() => Bool);
*)
Inv == Len(<<>>) >= step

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
Prop == TRUE

(*
  @type: (() => Bool);
*)
Liveness == Fairness => Prop

================================================================================
