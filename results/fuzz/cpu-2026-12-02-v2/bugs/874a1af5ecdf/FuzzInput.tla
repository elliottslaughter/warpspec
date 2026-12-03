------------------------------- MODULE FuzzInput -------------------------------

EXTENDS Integers, Sequences, FiniteSets, TLC

VARIABLE
  (*
    @type: { field0: (Bool -> Str) };
  *)
  var0

VARIABLE
  (*
    @type: Int;
  *)
  step

(*
  @type: ((MODEL, Seq(MODEL), Set(<<Seq(Str)>>), Seq(<<Bool>>)) => Bool);
*)
Op5(parameter1, parameter2, parameter3, parameter4) == FALSE

(*
  @type: (() => Bool);
*)
Init ==
  var0
      \in {
        ([field0 |-> [ terminalArg9 \in { TRUE, FALSE } |-> mapped7 ]]):
          mapped6 \in { <<{<<1>>}>>, <<{<<2>>}>>, <<{<<3>>}>> },
          mapped7 \in { "1", "2", "3" },
          mapped8 \in
            { <<<<{"value1_OF_MODEL"}, "1">>>>,
              <<<<{"value2_OF_MODEL"}, "2">>>>,
              <<<<{"value3_OF_MODEL"}, "3">>>> }
      }
    /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((\E actionParam10 \in ({
        filtered11 \in
          (LET (*
            @type: ((((<<Str>>) => Set(Str)), Seq(MODEL)) => { field3: Set(Str), field4: Set({ field2: Int }), field5: Int, field6: <<Seq(Int), Bool>> });
          *)
          LocalOp14(parameter12(_), parameter13) ==
            [field3 |-> { "1", "2", "3" },
              field4 |-> { [field2 |-> 1], [field2 |-> 2], [field2 |-> 3] },
              field5 |-> 1,
              field6 |-> <<<<1, 2, 3>>, FALSE>>]
          IN
          [field3 |-> { "1", "2", "3" },
            field4 |-> { [field2 |-> 1], [field2 |-> 2], [field2 |-> 3] },
            field5 |-> 1,
            field6 |-> <<<<1, 2, 3>>, FALSE>>])[
            "field4"
          ]:
          FALSE
      }
        \union { [field2 |-> 1], [field2 |-> 2], [field2 |-> 3] })
        \intersect { [field2 |-> 1], [field2 |-> 2], [field2 |-> 3] }:
        step < 5
          /\ var0' = [field0 |-> [ terminalArg15 \in { TRUE, FALSE } |-> "" ]]
          /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv ==
  Len((<<>>
    \o <<
      {[field1 |->
          <<
            "1", "value1_OF_MODEL", "value1_OF_MODEL", "value1_OF_MODEL", TRUE, "1"
          >>]}, {[field1 |->
          <<
            "2", "value2_OF_MODEL", "value2_OF_MODEL", "value2_OF_MODEL", FALSE,
            "2"
          >>]}, {[field1 |->
          <<
            "3", "value3_OF_MODEL", "value3_OF_MODEL", "value3_OF_MODEL", TRUE, "3"
          >>]}
    >>))
    < step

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
