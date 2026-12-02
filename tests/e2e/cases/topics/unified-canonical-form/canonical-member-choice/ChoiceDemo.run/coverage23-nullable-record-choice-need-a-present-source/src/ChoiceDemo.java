import normalizer.intrinsics.N;
class Item { int amount; }

class ChoiceDemo {
    static int run(@N.Nullable Item[] items, Item empty) {
        Item chosen;
        /* @normalizer-ir chosen = choose from items else empty */
        return chosen.amount;
    }
}
