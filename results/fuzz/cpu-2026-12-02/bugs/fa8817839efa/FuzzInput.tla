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
        ([field0 |-> [ terminalArg11 \in { TRUE, FALSE } |-> [field1 |-> ""] ],
          field2 |-> [field3 |-> FALSE]]):
          mapped6 \in
            (LET (*
              @type: ((MODEL, MODEL, Set(Bool)) => Set(Seq(Set(Seq(Int)))));
            *)
            LocalOp10(parameter7, parameter8, parameter9) ==
              { <<{<<1>>}>>, <<{<<2>>}>>, <<{<<3>>}>> }
            IN
            { <<{<<1>>}>>, <<{<<2>>}>>, <<{<<3>>}>> })
      }
    /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((\E actionParam12 \in {
        filtered13 \in
          UNION {(CASE ENABLED ({ [
                ((IF <<FALSE>>[1]
                THEN [field4 |->
                    [
                      terminalArg14 \in { 1, 2, 3 } |->
                        <<"default_OF_MODEL", "default_OF_MODEL", FALSE>>
                    ]]
                ELSE [field4 |->
                    [
                      terminalArg15 \in { 1, 2, 3 } |->
                        <<"default_OF_MODEL", "default_OF_MODEL", FALSE>>
                    ]])')[
                  "field4"
                ] EXCEPT
                  ![1] = <<"default_OF_MODEL", "default_OF_MODEL", FALSE>>
              ],
              [
                terminalArg16 \in { 1, 2, 3 } |->
                  <<"default_OF_MODEL", "default_OF_MODEL", FALSE>>
              ],
              [
                terminalArg17 \in { 1, 2, 3 } |->
                  <<"default_OF_MODEL", "default_OF_MODEL", FALSE>>
              ],
              [
                terminalArg18 \in { 1, 2, 3 } |->
                  <<"default_OF_MODEL", "default_OF_MODEL", FALSE>>
              ],
              [
                terminalArg19 \in { 1, 2, 3 } |->
                  <<"default_OF_MODEL", "default_OF_MODEL", FALSE>>
              ] }
              = { [
                  indexedArg20 \in {1} |->
                    <<"value1_OF_MODEL", "value1_OF_MODEL", TRUE>>
                ],
                [
                  indexedArg21 \in {2} |->
                    <<"value2_OF_MODEL", "value2_OF_MODEL", FALSE>>
                ],
                [
                  indexedArg22 \in {3} |->
                    <<"value3_OF_MODEL", "value3_OF_MODEL", TRUE>>
                ] })
              -> { <<"value1_OF_MODEL">>, <<"value2_OF_MODEL">> })}:
          FALSE
      }:
        step < 5
          /\ var0'
            = [field0 |->
                [ terminalArg23 \in { TRUE, FALSE } |-> [field1 |-> ""] ],
              field2 |-> [field3 |-> FALSE]]
          /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv ==
  (LET (*
    @type: ((((Seq(Int) -> MODEL) -> Int), MODEL) => Seq(MODEL));
  *)
  LocalOp5(parameter3, parameter4) ==
    IF FALSE
    THEN <<"value1_OF_MODEL", "value2_OF_MODEL">>
    ELSE <<"value1_OF_MODEL", "value2_OF_MODEL">>
  IN
  step)
    % 1
    <= step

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
