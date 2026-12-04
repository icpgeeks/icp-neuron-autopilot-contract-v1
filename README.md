# ICP Neuron Autopilot v1.0

ICP Neuron Autopilot helps maximize your NNS voting rewards. It provides a fallback for proposals your neurons have not voted on and prevents your neurons' voting power from declining due to inactivity. The contract accesses your neurons through hotkeys. All neurons remain under your control. This contract runs independently in its own canister.

- [Deploy and activate a contract through GeekFactory Hub](FAQ.md#deploying-and-activating-a-contract)
- [Build and verify a release](VERIFY.md)

## Key Parameters

- Certificate Length: 100 years
- Initial Cycles: 3T
- Critical Cycle Threshold: 0.5T
- Canister Freezing Threshold: 90 days

## Features

- Periodically checks proposals and casts fallback votes when less than 24 hours remain to vote.
- Uses your choice of Yes or No as the fallback vote, with No selected by default.
- Confirms following when needed to help prevent voting power from decreasing due to inactivity.
- Provides a history of recent runs and reports showing votes, following confirmations, and errors.
- Supports optional updates through the GeekFactory Hub if a new version is released.

## Important Notes and Risks

- All contract operations are fully defined in source code that is open and available for review.
- All contract interactions are performed at your own risk.
- Fallback voting does not assess proposals. It applies the same Yes or No choice to all neurons you connect and may vote before your followees do. A vote already cast cannot be changed.
- The contract requires cycles to operate. You are responsible for monitoring its balance and topping it up. Insufficient cycles can stop automation and eventually cause loss of the contract's data.
- Frequent fallback voting can substantially increase cycle consumption.
- Additional cycles may be required if NNS increases operational costs through governance decisions.
- Bugs, network failures, and changes to the Internet Computer or NNS may prevent the contract from working as expected. Votes, following confirmations, and voting rewards are not guaranteed.

## Disclaimer

This contract is provided as-is and used entirely at your own risk.

This description does not cover all possible risks, limitations, or edge cases. Actual contract logic, operations and limitations are defined solely by source code that is open and available for review.

## Resources

- [License](LICENSE)
- [Terms of Use](TERMS.md)
- [FAQ](FAQ.md)
- [GeekFactory Hub](https://github.com/geekfactory-core/hub)
