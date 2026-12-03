------------------------------- MODULE FuzzInput -------------------------------

EXTENDS Integers, Sequences, FiniteSets, TLC

VARIABLE
  (*
    @type: { field0: (Bool -> { field1: Str }), field2: { field3: Bool } };
  *)
  var0

VARIABLE
  (*
    @type: Int;
  *)
  step

(*
  @type: (() => <<(Str -> <<Int>>), <<Seq(MODEL)>>, MODEL, Bool>>);
*)
Op1 ==
  <<
    [ terminalArg2 \in { "1", "2", "3" } |-> <<1>> ], <<
      <<"value1_OF_MODEL", "value2_OF_MODEL">>
    >>, "default_OF_MODEL", FALSE
  >>

(*
  @type: (() => Bool);
*)
Init ==
  var0
      \in {
        ([field0 |->
            [ terminalArg12 \in { TRUE, FALSE } |-> [field1 |-> mapped10] ],
          field2 |-> [field3 |-> FALSE]]):
          mapped9 \in { <<{<<TRUE>>}>>, <<{<<FALSE>>}>> },
          mapped10 \in { "1", "2", "3" },
          mapped11 \in
            { <<<<{"value1_OF_MODEL"}, "1">>>>,
              <<<<{"value2_OF_MODEL"}, "2">>>>,
              <<<<{"value3_OF_MODEL"}, "3">>>> }
      }
    /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((\E actionParam13 \in ({
        filtered14 \in
          (LET (*
            @type: ((((<<Str>>) => Set(Str)), Seq(MODEL)) => { field5: Set(Str), field6: Set({ field4: Int }), field7: Int, field8: <<Seq(Int), Bool>> });
          *)
          LocalOp17(parameter15(_), parameter16) ==
            [field5 |-> { "1", "2", "3" },
              field6 |-> { [field4 |-> 1], [field4 |-> 2], [field4 |-> 3] },
              field7 |-> 1,
              field8 |-> <<<<1, 2, 3>>, FALSE>>]
          IN
          [field5 |-> { "1", "2", "3" },
            field6 |-> { [field4 |-> 1], [field4 |-> 2], [field4 |-> 3] },
            field7 |-> 1,
            field8 |-> <<<<1, 2, 3>>, FALSE>>])[
            "field6"
          ]:
          FALSE
      }
        \union { [field4 |-> 1], [field4 |-> 2], [field4 |-> 3] })
        \intersect { [field4 |-> 1], [field4 |-> 2], [field4 |-> 3] }:
        step < 5
          /\ var0'
            = [field0 |->
                [ terminalArg18 \in { TRUE, FALSE } |-> [field1 |-> ""] ],
              field2 |-> [field3 |-> FALSE]]
          /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv ==
  step
    <= Len(<<
      <<
        [
          indexedArg3 \in {[ indexedArg4 \in {"value1_OF_MODEL"} |-> 1 ]} |->
            "value1_OF_MODEL"
        ], "value1_OF_MODEL", 1, <<<<"1", "value1_OF_MODEL", TRUE>>>>
      >>, <<
        [
          indexedArg5 \in {[ indexedArg6 \in {"value2_OF_MODEL"} |-> 2 ]} |->
            "value2_OF_MODEL"
        ], "value2_OF_MODEL", 2, <<<<"2", "value2_OF_MODEL", FALSE>>>>
      >>, <<
        [
          indexedArg7 \in {[ indexedArg8 \in {"value3_OF_MODEL"} |-> 3 ]} |->
            "value3_OF_MODEL"
        ], "value3_OF_MODEL", 3, <<<<"3", "value3_OF_MODEL", TRUE>>>>
      >>
    >>)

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
