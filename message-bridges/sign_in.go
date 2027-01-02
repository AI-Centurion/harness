package main

import (
	"errors"
	"fmt"

	"maunium.net/go/mautrix/bridgev2"
)

// startSignIn links an account with its cookies.
func (p *program) startSignIn(cookies map[string]string) error {
	user, err := p.bridge.GetUserByMXID(p.context(), userAddress)
	if err != nil {
		return err
	}
	if p.signIn, err = p.bridge.Network.CreateLogin(p.context(), user, p.cookieSignIn); err != nil {
		return err
	}
	if _, err = p.signIn.Start(p.context()); err != nil {
		return err
	}
	process, ok := p.signIn.(bridgev2.LoginProcessCookies)
	if !ok {
		return errors.New("this sign-in does not take cookies")
	}
	step, err := process.SubmitCookies(p.context(), cookies)
	if err != nil {
		return err
	}
	if step.Type != bridgev2.LoginStepTypeComplete {
		stop(fmt.Sprintf("Signing in needs a step Harness does not know: %s", step.StepID))
	}
	emitLinked()
	return nil
}
