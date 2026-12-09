class Leaf { int fee; }
class Statement { Leaf first; Leaf second; }
class LocalShare {
    static Statement exportPair(Leaf source) {
        Statement result = new Statement();
        result.first = source;
        result.second = source;
        return result;
    }
}
