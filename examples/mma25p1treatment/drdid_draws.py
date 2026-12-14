"""Independent paired bootstrap indices using the project reference generator."""
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1]/"mma26p1melogit"))
from verify_measurement_error import Xoshiro256PlusPlus


def write_draws(n, reps, seed):
  rng = Xoshiro256PlusPlus(seed)
  limit = ((1<<64)-1)//n*n
  with Path("draws.csv").open("x") as out:
    for _ in range(reps):
      draw = []
      while len(draw)<n:
        value = rng.next_u64()
        if value<limit:
          draw.append(str(1+value%n))
      out.write(",".join(draw)+"\n")


if __name__=="__main__":
  write_draws(*map(int,sys.argv[1:]))
