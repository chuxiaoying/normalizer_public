class Leaf { int fee; }
class Statement { Leaf first; Leaf second; Statement zBack; }
class LocalCycle {
    static Statement exportSelf(int fee) {
        Leaf shared = new Leaf();
        shared.fee = fee;
        Statement result = new Statement();
        result.first = shared;
        result.second = shared;
        result.zBack = result;
        return result;
    }
}
