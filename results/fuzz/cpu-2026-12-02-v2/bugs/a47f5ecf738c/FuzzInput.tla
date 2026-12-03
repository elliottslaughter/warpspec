------------------------------- MODULE FuzzInput -------------------------------

EXTENDS Integers, Sequences, FiniteSets, TLC

VARIABLE
  (*
    @type: Set(MODEL);
  *)
  var0

VARIABLE
  (*
    @type: Int;
  *)
  var1

VARIABLE
  (*
    @type: Int;
  *)
  step

(*
  @type: (() => Seq(Set({ field0: MODEL, field1: MODEL, field2: MODEL, field3: Str })));
*)
Op2 ==
  [
    terminalArg3 \in { TRUE, FALSE } |->
      <<
        {[field0 |-> "value1_OF_MODEL",
          field1 |-> "value1_OF_MODEL",
          field2 |-> "value1_OF_MODEL",
          field3 |-> "1"]}, {[field0 |-> "value2_OF_MODEL",
          field1 |-> "value2_OF_MODEL",
          field2 |-> "value2_OF_MODEL",
          field3 |-> "2"]}, {[field0 |-> "value3_OF_MODEL",
          field1 |-> "value3_OF_MODEL",
          field2 |-> "value3_OF_MODEL",
          field3 |-> "3"]}
      >>
  ][
    FALSE
  ]

(*
  @type: (() => Bool);
*)
Act4 ==
  var0'
    = {
      (mapped5):
        mapped5 \in
          { (Head(<<
              <<[ indexedArg7 \in {"1"} |-> "value1_OF_MODEL" ]>>, <<
                [ indexedArg8 \in {"2"} |-> "value2_OF_MODEL" ]
              >>, <<[ indexedArg9 \in {"3"} |-> "value3_OF_MODEL" ]>>
            >>))[
              var1
            ][
              ""
            ],
            "default_OF_MODEL",
            "default_OF_MODEL",
            "default_OF_MODEL" },
        mapped6 \in var0
    }

(*
  @type: (() => Bool);
*)
Init ==
  var0
      = (IF \A q10 \in {
        filtered11 \in
          <<
            { {TRUE}, {FALSE} }, [field4 |->
                [ terminalArg12 \in { 1, 2, 3 } |-> FALSE ]]
          >>[
            1
          ]:
          FALSE
      }:
        FALSE
      THEN { "value1_OF_MODEL", "value2_OF_MODEL" }
      ELSE { "value1_OF_MODEL", "value2_OF_MODEL" })
    /\ var1 = 1
    /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((step < 5
        /\ var0'
          \in (CASE [field5 |->
                (CASE IsFiniteSet({ <<<<"1", [field8 |-> "1"]>>, <<1>>>>,
                    <<<<"2", [field8 |-> "2"]>>, <<2>>>>,
                    <<<<"3", [field8 |-> "3"]>>, <<3>>>> })
                    -> [field6 |-> <<TRUE, FALSE>>, field7 |-> <<FALSE>>])[
                  "field6"
                ]][
              "field5"
            ][
              1
            ]
              <=> FALSE
              -> { {"value1_OF_MODEL"}, {"value2_OF_MODEL"} })
        /\ var1' = var1
        /\ step' = step + 1))
    \/ UNCHANGED (<<var0, var1, step>>)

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
Spec == Init /\ []([Next]_(<<var0, var1, step>>)) /\ Fairness

(*
  @type: (() => Bool);
*)
Prop ==
  []((LET (*
    @type: (((MODEL -> Set(Seq(Int))), ((<<(MODEL -> MODEL)>>, Str) => (Str -> Seq(Bool)))) => Str);
  *)
  LocalOp15(parameter13, parameter14(_, _)) == ""
  IN
  "")
    \notin { "1", "2", "3" })
    ~> FALSE

(*
  @type: (() => Bool);
*)
Liveness == Fairness => Prop

================================================================================
