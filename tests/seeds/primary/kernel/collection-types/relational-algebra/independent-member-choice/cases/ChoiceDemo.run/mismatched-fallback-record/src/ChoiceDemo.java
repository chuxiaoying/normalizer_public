class Item { int amount; }
class Other { int amount; }

class ChoiceDemo {
    static int run(Item[] items, Other other) {
        Item chosen;
        /* @normalizer-ir chosen = choose from items else other */
        return chosen.amount;
    }
}
