class PairFactory { static int make() { int total=0; for (int outer=0; outer<2; outer++) { for (int inner=0; inner<3; inner++) { total += outer + inner; } } return total; } }
