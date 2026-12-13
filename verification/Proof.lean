
def rank : State → Nat
  | .is_mate n => 3 * n + 2
  | .all_valid_moves n => 3 * n + 1
  | .is_valid n => 3 * n

theorem decreases {child parent : State} (h : Calls child parent) :
    rank child < rank parent := by
  cases h <;> simp only [rank] <;> omega

theorem recursion_terminates : WellFounded Calls :=
  Subrelation.wf (fun h => decreases h) (measure rank).wf
