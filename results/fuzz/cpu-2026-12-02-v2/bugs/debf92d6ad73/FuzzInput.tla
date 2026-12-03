------------------------------- MODULE FuzzInput -------------------------------

EXTENDS Integers, Sequences, FiniteSets, TLC

VARIABLE
  (*
    @type: Seq(Seq((Bool -> Bool)));
  *)
  var0

VARIABLE
  (*
    @type: Int;
  *)
  step

(*
  @type: ((<<{ field2: Str, field3: Set(Bool) }, Bool>>) => Bool);
*)
Act3(actionArg2) ==
  var0'
    = <<
      <<[ indexedArg4 \in {TRUE} |-> TRUE ]>>, <<
        [ indexedArg5 \in {FALSE} |-> FALSE ]
      >>
    >>

(*
  @type: (() => Bool);
*)
Init ==
  var0
      = (IF FALSE \in { TRUE, FALSE }
      THEN <<
        <<<<[ indexedArg6 \in {TRUE} |-> TRUE ]>>>>, <<
          <<[ indexedArg7 \in {FALSE} |-> FALSE ]>>
        >>
      >>
      ELSE <<
        <<<<[ indexedArg8 \in {TRUE} |-> TRUE ]>>>>, <<
          <<[ indexedArg9 \in {FALSE} |-> FALSE ]>>
        >>
      >>)[
        1
      ]
    /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((\E actionParam10 \in {<<
        <<"", "default_OF_MODEL", "default_OF_MODEL", "default_OF_MODEL">>, [field4 |->
            "default_OF_MODEL",
          field5 |-> <<FALSE>>]
      >>[
        1
      ]}:
        step < 5
          /\ var0'
            = <<
              <<[ indexedArg11 \in {TRUE} |-> TRUE ]>>, <<
                [ indexedArg12 \in {FALSE} |-> FALSE ]
              >>
            >>
          /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv ==
  LET (*
    @type: (() => <<Bool, { field0: Bool, field1: <<Bool>> }>>);
  *)
  LocalOp1 == <<FALSE, [field0 |-> FALSE, field1 |-> <<FALSE>>]>>
  IN
  FALSE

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
