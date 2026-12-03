------------------------------- MODULE FuzzInput -------------------------------

EXTENDS Integers, Sequences, FiniteSets, TLC

VARIABLE
  (*
    @type: <<<<(MODEL -> Str)>>>>;
  *)
  var0

VARIABLE
  (*
    @type: Int;
  *)
  step

(*
  @type: ((((MODEL) => <<{ field0: Str }, Bool>>)) => Bool);
*)
Op2(parameter1(_)) == FALSE

(*
  @type: (() => Bool);
*)
Init ==
  var0
      = <<
        <<{TRUE}, {FALSE}>>, <<
          <<
            [ terminalArg5 \in { "value1_OF_MODEL", "value2_OF_MODEL" } |-> "" ]
          >>
        >>
      >>[
        2
      ]
    /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((\E actionParam6 \in {
        (1):
          mapped7 \in
            { (LET (*
                @type: ((Set(<<{ field1: Str, field2: Int }>>), Bool) => Str);
              *)
              LocalOp12(parameter10, parameter11) == ""
              IN
              ""),
              "",
              "",
              "",
              "",
              "" },
          mapped8 \in { TRUE, FALSE },
          mapped9 \in { <<{"1"}>>, <<{"2"}>>, <<{"3"}>> }
      }:
        step < 5
          /\ var0'
            = <<
              <<
                [
                  terminalArg13 \in { "value1_OF_MODEL", "value2_OF_MODEL" } |->
                    ""
                ]
              >>
            >>
          /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv ==
  \E q3 \in { (\A q4 \in { <<<<"value1_OF_MODEL", "value2_OF_MODEL">>, "">>,
      <<<<"value1_OF_MODEL", "value2_OF_MODEL">>, "">>,
      <<<<"value1_OF_MODEL", "value2_OF_MODEL">>, "">> }:
      FALSE),
    FALSE,
    FALSE,
    FALSE }:
    q3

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
