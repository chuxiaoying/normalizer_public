class Item { int amount; }

class ChoiceDemo {
    static int run(Item[] items, Item empty, Item independent) {
        Item chosen;
        /* @normalizer-ir chosen = choose from items else empty */
        return chosen.amount + independent.amount;
    }
}
