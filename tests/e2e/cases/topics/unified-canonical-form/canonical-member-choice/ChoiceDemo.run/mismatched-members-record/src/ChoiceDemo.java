class Item { int amount; }
class Other { int amount; }

class ChoiceDemo {
    static int run(Item[] items, Item empty, Other[] others) {
        Item chosen;
        /* @normalizer-ir chosen = choose from others else empty */
        return chosen.amount;
    }
}
