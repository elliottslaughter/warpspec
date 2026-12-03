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
  @type: ((Set(Set(MODEL))) => Bool);
*)
Op2(parameter1) == FALSE

(*
  @type: (() => Bool);
*)
Act3 == var0' \in <<{TRUE}, {FALSE}>>[1]

(*
  @type: (() => Bool);
*)
Init == var0 = FALSE /\ step = 0

(*
  @type: (() => Bool);
*)
Next ==
  ((\E actionParam4 \in {
        (FALSE):
          mapped5 \in
            DOMAIN ([
              terminalArg6 \in
                { [ indexedArg7 \in {<<"1">>} |-> <<{TRUE}>> ],
                  [ indexedArg8 \in {<<"2">>} |-> <<{FALSE}>> ],
                  [ indexedArg9 \in {<<"3">>} |-> <<{TRUE}>> ] } |->
                var0
            ])
      }:
        step < 5 /\ var0' = FALSE /\ step' = step + 1))
    \/ UNCHANGED (<<var0, step>>)

(*
  @type: (() => Bool);
*)
Inv == step >= 1

(*
  @type: (() => Bool);
*)
Fairness == SF_var0((FALSE \in { TRUE, FALSE }))

(*
  @type: (() => Bool);
*)
Spec == Init /\ []([Next]_(<<var0, step>>)) /\ Fairness

(*
  @type: (() => Bool);
*)
Prop == []([]FALSE)

(*
  @type: (() => Bool);
*)
Liveness == Fairness => Prop

================================================================================
