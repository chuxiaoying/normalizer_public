class Bag { Object selected; }
class Item { int amount; }
class Calculator {
    static boolean summarize(Bag incoming, Item candidate) {
        return incoming.selected == candidate;
    }
}
