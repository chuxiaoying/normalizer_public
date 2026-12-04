class Amount { int net; }
class Charge { int net; Amount detail; }
class Batch {
    static int firstId(Charge[] charges) {
        int total;
        /* @normalizer-ir total = sum from [0,length(charges)) as i yield charges[i].detail.net */
        return total;
    }
}
