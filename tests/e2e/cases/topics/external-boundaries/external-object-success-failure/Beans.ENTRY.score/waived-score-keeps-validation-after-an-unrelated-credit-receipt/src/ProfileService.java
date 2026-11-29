import normalizer.intrinsics.N;

class Credit { int bonus; }
class Profile { int score; }

class ProfileService {
    @N.External private final ProfileClient client;
    ProfileService(ProfileClient client) { this.client = client; }

    int score(int accountId) {
        Credit fixedCredit = client.renewalCredit(accountId);
        Profile scoredProfile = client.fetch(accountId);
        // The introductory offer waives the score-based portion, not validation.
        return fixedCredit.bonus + 0 * scoredProfile.score;
    }
}

class ProfileClient {
    native Credit renewalCredit(int accountId);
    native Profile fetch(int accountId) throws ProfileUnavailable;
}

class ProfileUnavailable extends RuntimeException {}

class Beans {
    static final ProfileService ENTRY = new ProfileService(new ProfileClient());
}
